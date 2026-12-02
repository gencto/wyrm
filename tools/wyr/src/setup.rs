//! `wyr setup --gateway https://<device address>:8445` (ADR 0051 §3): the first admin of a
//! new broker from the setup code of its image, through `wyrm_gateway_client::setup`.
//!
//! The code and the password are read from the terminal with echo off, or, when stdin is
//! no terminal, as its first and second line; never from the command line. The device's
//! CA is proven by the code before anything is sent, and pinned for every request after
//! that. `--ca-out` writes it as PEM: the `--gateway-ca` of `wyrm-mcp` and `wyrm-agent`.

use std::io::{BufRead, IsTerminal, Read, Write};
use std::path::PathBuf;
use wyrm_gateway_client::setup::{self, HASH_TIMEOUT};
use zeroize::Zeroizing;

use crate::Error;

#[derive(clap::Args, Debug)]
pub struct SetupArgs {
    /// The device's gateway: https://<address or wyrm-<site>.local>[:port] (a board
    /// image listens on 8445).
    #[arg(long)]
    pub gateway: String,
    /// The name of the first admin.
    #[arg(long, default_value = "admin")]
    pub user: String,
    /// Write the device's CA here as PEM (for `--gateway-ca` of wyrm-mcp and wyrm-agent).
    #[arg(long)]
    pub ca_out: Option<PathBuf>,
}

/// Where the code and the password come from: the terminal, or the lines of stdin.
enum Input {
    Terminal,
    Lines(std::io::StdinLock<'static>),
}

impl Input {
    fn open() -> Self {
        if std::io::stdin().is_terminal() {
            Input::Terminal
        } else {
            Input::Lines(std::io::stdin().lock())
        }
    }

    /// One secret: asked for with echo off on a terminal, else the next line of stdin.
    fn secret(&mut self, prompt: &str, what: &str) -> Result<Zeroizing<String>, Error> {
        let mut line = Zeroizing::new(String::new());
        match self {
            Input::Terminal => {
                let mut err = std::io::stderr();
                write!(err, "{prompt}")?;
                err.flush()?;
                let echo = Echo::off();
                let read: Result<(), Error> = if echo.raw() {
                    hidden_line(&mut std::io::stdin().lock()).map(|typed| line = typed)
                } else {
                    std::io::stdin()
                        .lock()
                        .read_line(&mut line)
                        .map(drop)
                        .map_err(Into::into)
                };
                // the echo is back before anything else is said
                drop(echo);
                writeln!(err)?;
                read?;
            }
            Input::Lines(lines) => {
                lines.read_line(&mut line)?;
            }
        }
        let text = Zeroizing::new(line.trim_end_matches(['\r', '\n']).to_owned());
        if text.is_empty() {
            return Err(format!("no {what} given").into());
        }
        Ok(text)
    }

    fn is_terminal(&self) -> bool {
        matches!(self, Input::Terminal)
    }
}

/// The terminal's echo, off while this lives (unix; elsewhere the input shows).
///
/// Off means raw input too: no line editing of the terminal and no signal from Ctrl-C,
/// so [`hidden_line`] reads the keys itself and a Ctrl-C ends the prompt as an error
/// that returns through `main`, with this guard dropped and the echo back on. A Ctrl-C
/// signal would kill `wyr` with the echo still off (issue #232).
struct Echo {
    #[cfg(unix)]
    saved: Option<rustix::termios::Termios>,
}

impl Echo {
    fn off() -> Self {
        #[cfg(unix)]
        {
            use rustix::termios::{
                tcgetattr, tcsetattr, LocalModes, OptionalActions, SpecialCodeIndex,
            };
            let stdin = std::io::stdin();
            let saved = tcgetattr(&stdin).ok();
            if let Some(t) = &saved {
                let mut quiet = t.clone();
                quiet
                    .local_modes
                    .remove(LocalModes::ECHO | LocalModes::ICANON | LocalModes::ISIG);
                quiet.special_codes[SpecialCodeIndex::VMIN] = 1;
                quiet.special_codes[SpecialCodeIndex::VTIME] = 0;
                if tcsetattr(&stdin, OptionalActions::Now, &quiet).is_err() {
                    return Echo { saved: None };
                }
            }
            Echo { saved }
        }
        #[cfg(not(unix))]
        Echo {}
    }

    /// The terminal is raw now: the keys are [`hidden_line`]'s to read.
    fn raw(&self) -> bool {
        #[cfg(unix)]
        {
            self.saved.is_some()
        }
        #[cfg(not(unix))]
        {
            false
        }
    }
}

/// Ctrl-C at a prompt: nothing was typed in, nothing is sent.
#[derive(Debug, thiserror::Error)]
#[error("cancelled (Ctrl-C): nothing was sent")]
pub struct Cancelled;

/// One line from a raw terminal (see [`Echo`]): Enter ends it, Backspace takes the last
/// character back, Ctrl-U the whole line, Ctrl-D on an empty line or the end of the input
/// ends it as it is, other control keys are left out. Ctrl-C is [`Cancelled`].
fn hidden_line(input: &mut impl Read) -> Result<Zeroizing<String>, Error> {
    let mut bytes = Zeroizing::new(Vec::new());
    let mut key = [0u8; 1];
    loop {
        if input.read(&mut key)? == 0 {
            break;
        }
        match key[0] {
            b'\r' | b'\n' => break,
            0x03 => return Err(Cancelled.into()),
            0x04 if bytes.is_empty() => break,
            0x7f | 0x08 => {
                // one character back: its UTF-8 continuation bytes and its first byte
                while let Some(b) = bytes.pop() {
                    if b & 0xc0 != 0x80 {
                        break;
                    }
                }
            }
            0x15 => bytes.clear(),
            b if b < 0x20 => {}
            b => bytes.push(b),
        }
    }
    let text = std::str::from_utf8(&bytes).map_err(|e| format!("the input is not UTF-8: {e}"))?;
    Ok(Zeroizing::new(text.to_owned()))
}

impl Drop for Echo {
    fn drop(&mut self) {
        #[cfg(unix)]
        if let Some(t) = &self.saved {
            let back = rustix::termios::tcsetattr(
                std::io::stdin(),
                rustix::termios::OptionalActions::Now,
                t,
            );
            if back.is_err() {
                eprintln!("wyr: the terminal's echo could not be turned back on: run `stty echo`");
            }
        }
    }
}

/// [`setup::Offer::ca_fp`] in 8 groups of 4, as Studio and `wyrmd ca fingerprint` show it.
fn grouped(fp: &str) -> String {
    fp.as_bytes()
        .chunks(4)
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join(" ")
}

/// `der` as one PEM certificate.
pub fn ca_pem(der: &[u8]) -> String {
    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD.encode(der);
    let mut out = String::from("-----BEGIN CERTIFICATE-----\n");
    for line in b64.as_bytes().chunks(64) {
        out.push_str(&String::from_utf8_lossy(line));
        out.push('\n');
    }
    out.push_str("-----END CERTIFICATE-----\n");
    out
}

pub async fn run(args: SetupArgs) -> Result<(), Error> {
    let mut input = Input::open();
    let code = input.secret("Setup code: ", "setup code")?;
    let pending = setup::begin(&args.gateway, &code).await?;
    let offer = pending.offer().clone();
    eprintln!(
        "The setup code proves this device's CA {} (site {}); its certificate is checked against {} from now on.",
        grouped(&offer.ca_fp),
        offer.site,
        pending.name()
    );
    let password = input.secret(&format!("Password for {}: ", args.user), "password")?;
    if input.is_terminal() {
        let again = input.secret("The password again: ", "password")?;
        if *again != *password {
            return Err("the two passwords differ: nothing was sent. Run wyr setup again".into());
        }
    }
    pending
        .finish(&code, &args.user, &password, HASH_TIMEOUT)
        .await?;
    out!(
        "Site {}: the first admin is the user {}, and the login works.",
        offer.site,
        args.user
    );
    out!(
        "The device's CA: {} (keep this code: Studio and `wyrmd ca fingerprint` on the device show the same one).",
        grouped(&offer.ca_fp)
    );
    if let Some(path) = &args.ca_out {
        std::fs::write(path, ca_pem(&offer.ca_der))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        out!(
            "The CA is in {} (PEM): give it as --gateway-ca to wyrm-mcp and wyrm-agent.",
            path.display()
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code")]
    use super::*;

    #[test]
    fn the_pem_is_the_der() {
        use rustls_pki_types::pem::PemObject as _;
        let der: Vec<u8> = (0..=255u8).cycle().take(1000).collect();
        let pem = ca_pem(&der);
        assert!(pem.starts_with("-----BEGIN CERTIFICATE-----\n"));
        assert!(pem.ends_with("-----END CERTIFICATE-----\n"));
        assert!(pem.lines().all(|l| l.len() <= 64));
        let back = rustls_pki_types::CertificateDer::from_pem_slice(pem.as_bytes()).unwrap();
        assert_eq!(back.as_ref(), &der[..]);
    }

    fn typed(keys: &[u8]) -> Result<String, Error> {
        hidden_line(&mut &keys[..]).map(|l| l.to_string())
    }

    /// Issue #232.1: a raw prompt reads the keys itself; Ctrl-C ends it as an error (the
    /// echo comes back as the error returns), never as a signal.
    #[test]
    fn a_raw_prompt_reads_the_keys() {
        assert_eq!(typed(b"abcd-efgh\r").unwrap(), "abcd-efgh");
        assert_eq!(typed(b"abc\n rest").unwrap(), "abc");
        assert_eq!(typed(b"abx\x7fc\r").unwrap(), "abc");
        assert_eq!(typed("pä\x08ss\r".as_bytes()).unwrap(), "pss");
        assert_eq!(typed(b"wrong\x15right\r").unwrap(), "right");
        assert_eq!(typed(b"a\x1bb\tc\r").unwrap(), "abc");
        assert_eq!(typed(b"\x04").unwrap(), "");
        assert_eq!(typed(b"to the end").unwrap(), "to the end");
        assert_eq!(typed("пароль\r".as_bytes()).unwrap(), "пароль");
        let e = typed(b"secr\x03et\r").unwrap_err();
        assert!(e.downcast_ref::<Cancelled>().is_some(), "{e}");
        assert!(typed(b"\xff\r").is_err());
    }

    #[test]
    fn the_code_reads_in_groups_of_four() {
        assert_eq!(
            grouped("de7263810b15bd9c80806f95fd2e5230"),
            "de72 6381 0b15 bd9c 8080 6f95 fd2e 5230"
        );
    }
}
