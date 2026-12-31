//! A Modbus TCP client (MBAP framing) over any stream, for the component form (ADR 0086).
//!
//! `tokio-modbus` has one, but only with tokio's `net`, which does not build for wasm32. This is
//! the same client on the stream of the host: one request, then its reply; the transaction id
//! counts from 0; a reply with another transaction id, unit or function code is a protocol error,
//! which drops the connection as in the native form. The PDUs of the replies are read by
//! `tokio-modbus` itself, so both forms decode with one code.

use std::io;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio_modbus::bytes::Bytes;
use tokio_modbus::client::{Client, Context};
use tokio_modbus::slave::SlaveContext;
use tokio_modbus::{ExceptionResponse, ProtocolError, Request, Response, Slave};

/// Transaction id, protocol id, length, unit id.
const HEADER: usize = 7;
/// Modbus over TCP.
const PROTOCOL: u16 = 0;
/// The largest PDU: a serial frame of 256 bytes without its address and CRC.
const MAX_PDU: usize = 253;
/// Sub-function of FC43: Read Device Identification.
const MEI_DEVICE_ID: u8 = 0x0E;

/// A Modbus TCP client on `transport`, addressing `slave`.
pub(crate) fn attach_slave<T>(transport: T, slave: Slave) -> Context
where
    T: AsyncRead + AsyncWrite + Send + Unpin + 'static,
{
    let client: Box<dyn Client> = Box::new(Mbap {
        io: Some(transport),
        next: 0,
        unit: slave.into(),
    });
    client.into()
}

struct Mbap<T> {
    /// `None`: disconnected.
    io: Option<T>,
    next: u16,
    unit: u8,
}

fn invalid(what: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.into())
}

fn too_long() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "request PDU size exceeded")
}

fn words(pdu: &mut Vec<u8>, words: &[u16]) -> io::Result<()> {
    let n = u16::try_from(words.len()).map_err(|_many| too_long())?;
    let bytes = u8::try_from(words.len() * 2).map_err(|_many| too_long())?;
    pdu.extend(n.to_be_bytes());
    pdu.push(bytes);
    pdu.extend(words.iter().flat_map(|w| w.to_be_bytes()));
    Ok(())
}

/// The PDU of `req`, as `tokio-modbus` writes it.
fn request_pdu(req: &Request<'_>) -> io::Result<Vec<u8>> {
    let mut pdu = vec![req.function_code().value()];
    let pair = |pdu: &mut Vec<u8>, a: u16, b: u16| {
        pdu.extend(a.to_be_bytes());
        pdu.extend(b.to_be_bytes());
    };
    match req {
        Request::ReadCoils(a, n)
        | Request::ReadDiscreteInputs(a, n)
        | Request::ReadInputRegisters(a, n)
        | Request::ReadHoldingRegisters(a, n) => pair(&mut pdu, *a, *n),
        Request::WriteSingleCoil(a, on) => pair(&mut pdu, *a, if *on { 0xFF00 } else { 0 }),
        Request::WriteSingleRegister(a, w) => pair(&mut pdu, *a, *w),
        Request::WriteMultipleCoils(a, coils) => {
            let n = u16::try_from(coils.len()).map_err(|_many| too_long())?;
            let packed = coils.len().div_ceil(8);
            pair(&mut pdu, *a, n);
            pdu.push(u8::try_from(packed).map_err(|_many| too_long())?);
            let at = pdu.len();
            pdu.resize(at + packed, 0);
            for (i, _on) in coils.iter().enumerate().filter(|(_, on)| **on) {
                if let Some(byte) = pdu.get_mut(at + i / 8) {
                    *byte |= 1 << (i % 8);
                }
            }
        }
        Request::WriteMultipleRegisters(a, w) => {
            pdu.extend(a.to_be_bytes());
            words(&mut pdu, w)?;
        }
        Request::ReportServerId => {}
        Request::MaskWriteRegister(a, and, or) => {
            pair(&mut pdu, *a, *and);
            pdu.extend(or.to_be_bytes());
        }
        Request::ReadWriteMultipleRegisters(read, n, write, w) => {
            pair(&mut pdu, *read, *n);
            pdu.extend(write.to_be_bytes());
            words(&mut pdu, w)?;
        }
        Request::ReadDeviceIdentification(code, object) => {
            pdu.extend([MEI_DEVICE_ID, code.value(), *object]);
        }
        Request::Custom(_, data) => pdu.extend(data.iter()),
    }
    match pdu.len() > MAX_PDU {
        true => Err(too_long()),
        false => Ok(pdu),
    }
}

/// A reply PDU: a response, or the exception of the device.
fn reply_pdu(pdu: Vec<u8>) -> io::Result<Result<Response, ExceptionResponse>> {
    let code = *pdu.first().ok_or_else(|| invalid("empty PDU"))?;
    let bytes = Bytes::from(pdu);
    Ok(match code < 0x80 {
        true => Ok(Response::try_from(bytes)?),
        false => Err(ExceptionResponse::try_from(bytes)?),
    })
}

impl<T: AsyncRead + AsyncWrite + Send + Unpin> Mbap<T> {
    async fn round_trip(&mut self, req: Request<'_>) -> tokio_modbus::Result<Response> {
        let function = req.function_code();
        let pdu = request_pdu(&req)?;
        let (id, unit) = (self.next, self.unit);
        self.next = id.wrapping_add(1);
        let io = self
            .io
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotConnected, "disconnected"))?;
        // one write for the frame: a device may take a header alone for a broken request
        let len = u16::try_from(pdu.len() + 1).map_err(|_many| too_long())?;
        let mut frame = Vec::with_capacity(HEADER + pdu.len());
        frame.extend(id.to_be_bytes());
        frame.extend(PROTOCOL.to_be_bytes());
        frame.extend(len.to_be_bytes());
        frame.push(unit);
        frame.extend(pdu);
        io.write_all(&frame).await?;
        io.flush().await?;

        let mut head = [0u8; HEADER];
        io.read_exact(&mut head).await?;
        let [id_hi, id_lo, proto_hi, proto_lo, len_hi, len_lo, got_unit] = head;
        let len = usize::from(u16::from_be_bytes([len_hi, len_lo]));
        // the length counts the unit id too
        let Some(pdu_len) = len.checked_sub(1) else {
            return Err(invalid(format!("Invalid data length: {len}")).into());
        };
        let protocol = u16::from_be_bytes([proto_hi, proto_lo]);
        if protocol != PROTOCOL {
            return Err(invalid(format!(
                "Invalid protocol identifier: expected = {PROTOCOL}, actual = {protocol}"
            ))
            .into());
        }
        let mut pdu = vec![0u8; pdu_len];
        io.read_exact(&mut pdu).await?;
        let result = reply_pdu(pdu)?;
        let got = (u16::from_be_bytes([id_hi, id_lo]), got_unit);
        if got != (id, unit) {
            let message = format!(
                "expected/request = (transaction {id}, unit {unit}), actual/response = \
                 (transaction {}, unit {})",
                got.0, got.1
            );
            return Err(ProtocolError::HeaderMismatch { message, result }.into());
        }
        let replied = match &result {
            Ok(r) => r.function_code(),
            Err(e) => e.function,
        };
        if replied != function {
            return Err(ProtocolError::FunctionCodeMismatch {
                request: function,
                result,
            }
            .into());
        }
        Ok(result.map_err(|e| e.exception))
    }
}

impl<T> SlaveContext for Mbap<T> {
    fn set_slave(&mut self, slave: Slave) {
        self.unit = slave.into();
    }
}

#[async_trait::async_trait]
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Client for Mbap<T> {
    async fn call(&mut self, req: Request<'_>) -> tokio_modbus::Result<Response> {
        // a `Request<'_>` in an `async_trait` future: own it first
        let req: Request<'static> = req.into_owned();
        self.round_trip(req).await
    }

    async fn disconnect(&mut self) -> io::Result<()> {
        let Some(mut io) = self.io.take() else {
            return Ok(());
        };
        match io.shutdown().await {
            Err(e)
                if !matches!(
                    e.kind(),
                    io::ErrorKind::NotConnected | io::ErrorKind::BrokenPipe
                ) =>
            {
                Err(e)
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test code: a failed step fails the test"
)]
mod tests {
    use super::*;
    use std::borrow::Cow;
    use std::time::Duration;
    use tokio::net::{TcpListener, TcpStream};
    use tokio_modbus::client::{Reader, Writer};
    use tokio_modbus::prelude::ReadCode;
    use tokio_modbus::ExceptionCode;

    fn requests() -> Vec<Request<'static>> {
        vec![
            Request::ReadCoils(3, 11),
            Request::ReadDiscreteInputs(0, 1),
            Request::ReadInputRegisters(65_535, 1),
            Request::ReadHoldingRegisters(100, 125),
            Request::WriteSingleCoil(7, true),
            Request::WriteSingleCoil(7, false),
            Request::WriteSingleRegister(9, 0xBEEF),
            Request::WriteMultipleCoils(
                20,
                Cow::Owned(vec![
                    true, false, true, true, false, false, false, false, true, true,
                ]),
            ),
            Request::WriteMultipleRegisters(30, Cow::Owned((0..123).collect())),
            Request::ReportServerId,
            Request::MaskWriteRegister(4, 0xF0F0, 0x0A0A),
            Request::ReadWriteMultipleRegisters(1, 2, 3, Cow::Owned(vec![4, 5])),
            Request::ReadDeviceIdentification(ReadCode::Basic, 0),
            Request::Custom(0x41, Cow::Owned(vec![1, 2, 3])),
        ]
    }

    /// What a client sends for `requests` in a row on one connection. The device answers each
    /// with an exception, so the next one goes out.
    async fn sent(by_tokio_modbus: bool, requests: Vec<Request<'static>>) -> Vec<Vec<u8>> {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut s, _) = listener.accept().await.unwrap();
            let mut all = Vec::new();
            loop {
                let mut frame = vec![0u8; HEADER];
                if s.read_exact(&mut frame).await.is_err() {
                    return all;
                }
                let len = usize::from(u16::from_be_bytes([frame[4], frame[5]]));
                frame.resize(HEADER + len - 1, 0);
                s.read_exact(&mut frame[HEADER..]).await.unwrap();
                let (id, unit, function) = (&frame[..2], frame[6], frame[7]);
                let reply = [id, &[0, 0, 0, 3, unit, function | 0x80, 4]].concat();
                s.write_all(&reply).await.unwrap();
                all.push(frame);
            }
        });
        let mut ctx = match by_tokio_modbus {
            true => tokio_modbus::client::tcp::connect_slave(addr, Slave(17))
                .await
                .unwrap(),
            false => attach_slave(TcpStream::connect(addr).await.unwrap(), Slave(17)),
        };
        for req in requests {
            let call = ctx.call(req.clone());
            let answer = tokio::time::timeout(Duration::from_secs(5), call).await;
            assert!(
                matches!(answer, Ok(Ok(Err(ExceptionCode::ServerDeviceFailure)))),
                "{req:?}: {answer:?}"
            );
        }
        ctx.disconnect().await.unwrap();
        server.await.unwrap()
    }

    /// The component's frames are those of the native form, byte for byte: every request of
    /// `tokio-modbus`, in a row on one connection, so each has the transaction id of its place.
    #[tokio::test]
    async fn requests_go_out_as_tokio_modbus_sends_them() {
        let (ours, theirs) = (sent(false, requests()).await, sent(true, requests()).await);
        assert_eq!(ours.len(), requests().len());
        for ((ours, theirs), req) in ours.iter().zip(&theirs).zip(requests()) {
            assert_eq!(ours, theirs, "{req:?}");
        }
        let ids: Vec<u16> = ours
            .iter()
            .map(|f| u16::from_be_bytes([f[0], f[1]]))
            .collect();
        assert_eq!(ids, (0..requests().len() as u16).collect::<Vec<_>>());
    }

    #[test]
    fn a_request_beyond_one_frame_is_refused() {
        let long = Request::Custom(0x41, Cow::Owned(vec![0; MAX_PDU]));
        assert!(request_pdu(&long).is_err());
        let fits = Request::Custom(0x41, Cow::Owned(vec![0; MAX_PDU - 1]));
        assert_eq!(request_pdu(&fits).unwrap().len(), MAX_PDU);
    }

    /// Against the simulator: replies, an exception of the device, the unit of each request.
    #[tokio::test]
    async fn replies_and_exceptions_of_a_device() {
        let (addr, dev, _task) = crate::sim::spawn("127.0.0.1:0").await.unwrap();
        {
            let mut t = dev.lock().unwrap();
            t.holding[10] = 1010;
            t.coils[3] = true;
        }
        let mut ctx = attach_slave(TcpStream::connect(addr).await.unwrap(), Slave(1));
        assert_eq!(
            ctx.read_holding_registers(10, 2).await.unwrap(),
            Ok(vec![1010, 0])
        );
        assert_eq!(
            ctx.read_coils(2, 3).await.unwrap(),
            Ok(vec![false, true, false])
        );
        ctx.write_multiple_registers(11, &[7, 8])
            .await
            .unwrap()
            .unwrap();
        ctx.write_single_coil(3, false).await.unwrap().unwrap();
        ctx.set_slave(Slave(9));
        assert_eq!(
            ctx.read_holding_registers(60_000, 1).await.unwrap(),
            Err(ExceptionCode::IllegalDataAddress)
        );
        {
            let t = dev.lock().unwrap();
            assert_eq!(&t.holding[10..13], [1010, 7, 8]);
            assert!(!t.coils[3]);
            assert!(t.units.contains(&1) && t.units.contains(&9));
        }
        ctx.disconnect().await.unwrap();
        let gone = ctx.read_holding_registers(10, 1).await.unwrap_err();
        assert!(
            matches!(gone, tokio_modbus::Error::Transport(_)),
            "{gone:?}"
        );
    }

    /// One reply of a device that answers `reply(request frame)`.
    async fn answered(reply: impl FnOnce(&[u8]) -> Vec<u8>) -> tokio_modbus::Result<Vec<u16>> {
        let (ours, mut theirs) = tokio::io::duplex(1024);
        let mut ctx = attach_slave(ours, Slave(5));
        let call = ctx.read_holding_registers(1, 1);
        let device = async {
            let mut frame = [0u8; 12];
            theirs.read_exact(&mut frame).await.unwrap();
            theirs.write_all(&reply(&frame)).await.unwrap();
        };
        let (r, ()) = tokio::join!(call, device);
        r
    }

    /// A reply that is not the answer to the request is never taken for it.
    #[tokio::test]
    async fn a_reply_to_another_request_is_refused() {
        let good = |f: &[u8]| vec![f[0], f[1], 0, 0, 0, 5, f[6], 3, 2, 0x12, 0x34];
        assert_eq!(answered(good).await.unwrap(), Ok(vec![0x1234]));
        let header = |r: tokio_modbus::Result<Vec<u16>>| {
            let e = r.unwrap_err();
            assert!(
                matches!(
                    e,
                    tokio_modbus::Error::Protocol(ProtocolError::HeaderMismatch { .. })
                ),
                "{e:?}"
            );
        };
        // another transaction
        header(
            answered(|f| {
                let mut r = good(f);
                r[1] ^= 1;
                r
            })
            .await,
        );
        // another unit
        header(
            answered(|f| {
                let mut r = good(f);
                r[6] = 6;
                r
            })
            .await,
        );
        // another function
        let other = answered(|f| vec![f[0], f[1], 0, 0, 0, 5, f[6], 4, 2, 0x12, 0x34]).await;
        assert!(
            matches!(
                other,
                Err(tokio_modbus::Error::Protocol(
                    ProtocolError::FunctionCodeMismatch { .. }
                ))
            ),
            "{other:?}"
        );
        // not Modbus, and a length of nothing
        let transport = |r: tokio_modbus::Result<Vec<u16>>| {
            assert!(matches!(r, Err(tokio_modbus::Error::Transport(_))), "{r:?}");
        };
        transport(
            answered(|f| {
                let mut r = good(f);
                r[3] = 1;
                r
            })
            .await,
        );
        transport(answered(|f| vec![f[0], f[1], 0, 0, 0, 0, f[6]]).await);
    }
}
