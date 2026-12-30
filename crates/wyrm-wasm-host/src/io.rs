//! The interfaces of `wyrm:io@0.1.0` that an app imports (ADR 0086). Each call goes to the
//! caller's [`BufferHost`](wyrm_link_api::buffer::BufferHost), as those of `wyrm:app/host` do, so
//! grants, bounds and times are the native host's.

use std::net::IpAddr;

use wyrm_core::Status;
use wyrm_link_api::io::{Flow, Parity, Rs485};
use wyrm_link_api::{AppError, Host as _, PortId, SerialSettings, SockId, UdpOptions};

use super::app4_world::wyrm::io::{clock, serial, udp};
use super::Ctx;

type Answer<T> = wasmtime::Result<Result<T, Vec<u8>>>;

fn answer<T>(r: Result<T, AppError>) -> Answer<T> {
    Ok(r.map_err(|e| e.to_cbor()))
}

/// More than the longest IP literal.
const MAX_IP_LEN: usize = 64;

pub(crate) fn ip(s: &str) -> Result<IpAddr, AppError> {
    // the component's text may be as long as its memory: not repeated before it is measured
    if s.len() > MAX_IP_LEN {
        return Err(AppError::new(
            Status::InvalidParameter,
            "an address: an IP literal",
        ));
    }
    s.parse().map_err(|_not_an_address| {
        AppError::new(Status::InvalidParameter, format!("{s:?}: an IP literal"))
    })
}

pub(crate) fn opt_ip(s: Option<&str>) -> Result<Option<IpAddr>, AppError> {
    s.map(ip).transpose()
}

impl clock::Host for Ctx {
    fn monotonic_us(&mut self) -> wasmtime::Result<u64> {
        Ok(self.app()?.monotonic_us())
    }

    fn now_us(&mut self) -> wasmtime::Result<u64> {
        Ok(self.app()?.now_us())
    }
}

impl udp::Host for Ctx {
    fn bind(&mut self, o: udp::Options) -> Answer<u32> {
        let h = self.app()?;
        answer(opt_ip(o.addr.as_deref()).and_then(|addr| {
            h.udp_bind(&UdpOptions {
                port: o.port,
                addr,
                ipv6: o.ipv6,
                broadcast: o.broadcast,
                reuse: o.reuse,
            })
            .map(|s| s.0)
        }))
    }

    fn local_addr(&mut self, sock: u32) -> Answer<(String, u16)> {
        answer(
            self.app()?
                .udp_local_addr(SockId(sock))
                .map(|(a, p)| (a.to_string(), p)),
        )
    }

    fn route(&mut self, addr: String) -> Answer<String> {
        let h = self.app()?;
        answer(
            ip(&addr)
                .and_then(|a| h.udp_route(a))
                .map(|a| a.to_string()),
        )
    }

    fn resolve(&mut self, host: String, timeout_ms: u32) -> Answer<Vec<String>> {
        answer(
            self.app()?
                .udp_resolve(&host, timeout_ms)
                .map(|all| all.iter().map(ToString::to_string).collect()),
        )
    }

    fn send(&mut self, sock: u32, addr: String, port: u16, data: Vec<u8>) -> Answer<()> {
        let h = self.app()?;
        answer(ip(&addr).and_then(|a| h.udp_send(SockId(sock), a, port, &data)))
    }

    fn recv(&mut self, sock: u32, max: u32, timeout_ms: u32) -> Answer<Option<udp::Datagram>> {
        answer(
            self.app()?
                .udp_recv(SockId(sock), max, timeout_ms)
                .map(|d| {
                    d.map(|d| udp::Datagram {
                        addr: d.addr.to_string(),
                        port: d.port,
                        data: d.data,
                        truncated: d.truncated,
                    })
                }),
        )
    }

    fn join(&mut self, sock: u32, group: String, local: Option<String>) -> Answer<()> {
        let h = self.app()?;
        answer(ip(&group).and_then(|g| {
            let local = local.as_deref().map(ip).transpose()?;
            h.udp_join(SockId(sock), g, local)
        }))
    }

    fn leave(&mut self, sock: u32, group: String, local: Option<String>) -> Answer<()> {
        let h = self.app()?;
        answer(ip(&group).and_then(|g| {
            let local = local.as_deref().map(ip).transpose()?;
            h.udp_leave(SockId(sock), g, local)
        }))
    }

    fn multicast(&mut self, sock: u32, ttl: u8, loopback: bool) -> Answer<()> {
        answer(self.app()?.udp_multicast(SockId(sock), ttl, loopback))
    }

    fn close(&mut self, sock: u32) -> wasmtime::Result<()> {
        self.app()?.udp_close(SockId(sock));
        Ok(())
    }
}

fn settings(s: &serial::Settings) -> SerialSettings {
    SerialSettings {
        baud: s.baud,
        data_bits: s.data_bits,
        parity: match s.parity {
            serial::Parity::None => Parity::None,
            serial::Parity::Even => Parity::Even,
            serial::Parity::Odd => Parity::Odd,
        },
        stop_bits: s.stop_bits,
        flow: match s.flow {
            serial::Flow::None => Flow::None,
            serial::Flow::Software => Flow::Software,
            serial::Flow::Hardware => Flow::Hardware,
        },
        quiet_us: s.quiet_us,
        rs485: s.rs485.map(|r| Rs485 {
            rts_when_sending: r.rts_when_sending,
            before_us: r.before_us,
            after_us: r.after_us,
            echo: r.echo,
        }),
    }
}

impl serial::Host for Ctx {
    fn names(&mut self) -> wasmtime::Result<Vec<String>> {
        Ok(self.app()?.serial_names())
    }

    fn open(&mut self, name: String, s: serial::Settings) -> Answer<u32> {
        answer(self.app()?.serial_open(&name, &settings(&s)).map(|p| p.0))
    }

    fn configure(&mut self, port: u32, s: serial::Settings) -> Answer<()> {
        answer(self.app()?.serial_configure(PortId(port), &settings(&s)))
    }

    fn write(&mut self, port: u32, data: Vec<u8>, timeout_ms: u32) -> Answer<()> {
        answer(self.app()?.serial_write(PortId(port), &data, timeout_ms))
    }

    fn recv(&mut self, port: u32, max: u32, timeout_ms: u32, gap_us: u32) -> Answer<Vec<u8>> {
        answer(
            self.app()?
                .serial_recv(PortId(port), max, timeout_ms, gap_us),
        )
    }

    fn clear(&mut self, port: u32, input: bool, output: bool) -> Answer<()> {
        answer(self.app()?.serial_clear(PortId(port), input, output))
    }

    fn set_lines(&mut self, port: u32, rts: Option<bool>, dtr: Option<bool>) -> Answer<()> {
        answer(self.app()?.serial_set_lines(PortId(port), rts, dtr))
    }

    fn lines(&mut self, port: u32) -> Answer<serial::Modem> {
        answer(
            self.app()?
                .serial_lines(PortId(port))
                .map(|l| serial::Modem {
                    cts: l.cts,
                    dsr: l.dsr,
                    ri: l.ri,
                    cd: l.cd,
                }),
        )
    }

    fn send_break(&mut self, port: u32, ms: u32) -> Answer<()> {
        answer(self.app()?.serial_break(PortId(port), ms))
    }

    fn close(&mut self, port: u32) -> wasmtime::Result<()> {
        self.app()?.serial_close(PortId(port));
        Ok(())
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "test code: a failed step fails the test"
)]
mod tests {
    use super::*;

    #[test]
    fn a_long_address_is_not_repeated() {
        assert_eq!(ip("10.0.0.1").unwrap(), IpAddr::from([10, 0, 0, 1]));
        assert!(ip("ffff:ffff:ffff:ffff:ffff:ffff:255.255.255.255").is_ok());
        assert!(ip("a.example").unwrap_err().msg.contains("a.example"));
        let e = ip(&"x".repeat(10 << 20)).unwrap_err();
        assert_eq!(e.status, Status::InvalidParameter);
        assert!(e.msg.len() < 100, "{} bytes", e.msg.len());
    }
}
