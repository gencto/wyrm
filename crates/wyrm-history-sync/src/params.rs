//! A target's params (docs/rust-rules.md rules 7, 8): one reader for every target. [`Params`]
//! takes each param by name out of the link's params, [`Params::end`] refuses what is left,
//! and a refusal is a [`ParamError`] that names the param.

use wyrm_core::args::{ArgValue, Fault};
use wyrm_core::decode::{DecodeError, Record};

use crate::Map;
use wyrm_link_net::http::{loopback, TargetUrlError};

/// The wait for the target when `timeout_ms` is absent.
pub const DEFAULT_TIMEOUT_MS: u32 = 10_000;
const TIMEOUT_MS: (u32, u32) = (100, 60_000);
/// The longest `ttl_days`: 100 years.
const MAX_TTL_DAYS: u32 = 36_500;
const DAY_S: f64 = 86_400.0;

/// How a target that is not on loopback is kept out of the clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instead {
    /// The URL chooses: `https://`.
    Https,
    /// A switch chooses: only loopback goes without TLS.
    Loopback,
}

impl std::fmt::Display for Instead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Https => "use https://, or insecure_plaintext",
            Self::Loopback => "only to loopback, or with insecure_plaintext",
        })
    }
}

/// Why a target's params are refused.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ParamError {
    /// A value of another type.
    #[error("params.{0}")]
    Type(DecodeError),
    /// A required param is absent, `null` or blank; `hint` says what goes there.
    #[error("params.{name}: {hint}")]
    Missing {
        name: &'static str,
        hint: &'static str,
    },
    /// No number of the param's type.
    #[error("params.{name}: {min} to {max} ({fault})")]
    NotNumber {
        name: &'static str,
        min: u64,
        max: u64,
        fault: Fault,
    },
    #[error("params.{name}: {min} to {max}")]
    OutOfRange {
        name: &'static str,
        min: u64,
        max: u64,
    },
    /// A text the param does not take; `takes` says what it does.
    #[error("params.{name}: {given:?}: {takes}")]
    NotTaken {
        name: &'static str,
        given: String,
        takes: &'static str,
    },
    /// A text that breaks the param's rule.
    #[error("params.{name}: {rule}")]
    Rule {
        name: &'static str,
        rule: &'static str,
    },
    /// A text that is no value of the param at all.
    #[error("params.{name}: {given:?}")]
    Refused { name: &'static str, given: String },
    #[error(transparent)]
    Url(#[from] TargetUrlError),
    /// No TLS to a host that is not loopback, without `insecure_plaintext`.
    #[error("params.{name}: {value} sends {sends} in the clear; {instead}")]
    InTheClear {
        name: &'static str,
        value: String,
        sends: &'static str,
        instead: Instead,
    },
    /// No param of the target.
    #[error("params.{name}: unknown")]
    Unknown { name: String },
}

/// A target's params while its config takes them.
pub struct Params(Record);

impl Params {
    pub fn of(cfg: &Map) -> Self {
        Self(Record::of(cfg.clone()))
    }

    /// A text param, trimmed; absent, `null` and blank are `None`.
    pub fn text(&mut self, name: &'static str) -> Result<Option<String>, ParamError> {
        let s = self.0.opt::<String>(name).map_err(ParamError::Type)?;
        Ok(s.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty()))
    }

    /// A text param that must be there.
    pub fn need(&mut self, name: &'static str, hint: &'static str) -> Result<String, ParamError> {
        self.text(name)?.ok_or(ParamError::Missing { name, hint })
    }

    /// A true/false param; absent and `null` are `default`.
    pub fn flag(&mut self, name: &'static str, default: bool) -> Result<bool, ParamError> {
        self.0.or(name, default).map_err(ParamError::Type)
    }

    /// A number param; absent is `None`, `null` (no number) is refused.
    fn number<T: ArgValue>(
        &mut self,
        name: &'static str,
        min: u64,
        max: u64,
    ) -> Result<Option<T>, ParamError> {
        self.0
            .present(name)
            .map(|mut v| T::from_value(&mut v))
            .transpose()
            .map_err(|fault| ParamError::NotNumber {
                name,
                min,
                max,
                fault,
            })
    }

    /// A whole number of `min` to `max`; absent is `None`.
    pub fn whole<T>(&mut self, name: &'static str, min: T, max: T) -> Result<Option<T>, ParamError>
    where
        T: ArgValue + Copy + PartialOrd + Into<u64>,
    {
        let (lo, hi) = (min.into(), max.into());
        match self.number::<T>(name, lo, hi)? {
            Some(v) if v < min || v > max => Err(ParamError::OutOfRange {
                name,
                min: lo,
                max: hi,
            }),
            v => Ok(v),
        }
    }

    /// `port`: 1 to 65535, or the target's own.
    pub fn port(&mut self, default: u16) -> Result<u16, ParamError> {
        Ok(self.whole("port", 1, u16::MAX)?.unwrap_or(default))
    }

    /// `timeout_ms`: 100 to 60 000, [`DEFAULT_TIMEOUT_MS`] when absent.
    pub fn timeout_ms(&mut self) -> Result<u32, ParamError> {
        let (min, max) = TIMEOUT_MS;
        Ok(self
            .whole("timeout_ms", min, max)?
            .unwrap_or(DEFAULT_TIMEOUT_MS))
    }

    /// `ttl_days` (0 to 36 500, a fraction allowed) as whole seconds; absent and 0 days are
    /// `None`: no expiration.
    pub fn ttl_days<T: TryFrom<i64>>(&mut self) -> Result<Option<T>, ParamError> {
        let name = "ttl_days";
        let (min, max) = (0, u64::from(MAX_TTL_DAYS));
        let Some(d) = self.number::<f64>(name, min, max)? else {
            return Ok(None);
        };
        let refused = ParamError::OutOfRange { name, min, max };
        if !(0.0..=f64::from(MAX_TTL_DAYS)).contains(&d) {
            return Err(refused);
        }
        // whole seconds (d ≤ 36 500 days is far below 2^53)
        let s = wyrm_core::value::whole((d * DAY_S).round())
            .ok()
            .and_then(|s| T::try_from(s).ok())
            .ok_or(refused)?;
        Ok((d > 0.0).then_some(s))
    }

    /// Takes `insecure_plaintext` and refuses a target without TLS that is not on loopback
    /// unless it is set. `name` is the param that chose no TLS, `value` what it holds, `sends`
    /// what would go in the clear.
    pub fn clear(
        &mut self,
        tls: bool,
        host: &str,
        name: &'static str,
        value: &str,
        sends: &'static str,
        instead: Instead,
    ) -> Result<(), ParamError> {
        let insecure = self.flag("insecure_plaintext", false)?;
        if tls || loopback(host) || insecure {
            return Ok(());
        }
        Err(ParamError::InTheClear {
            name,
            value: value.to_owned(),
            sends,
            instead,
        })
    }

    /// Every param is taken: what is left is no param of the target.
    pub fn end(self) -> Result<(), ParamError> {
        match self.0.rest().into_keys().next() {
            Some(name) => Err(ParamError::Unknown { name }),
            None => Ok(()),
        }
    }
}
