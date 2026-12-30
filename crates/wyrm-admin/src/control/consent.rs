//! Consent (ADR 0087 §1): what code may do and a person must have seen, as values. The readers
//! ([`ParamsReach`], [`HostGrants`], the
//! [`Capabilities`](wyrm_link_sdk::package::Capabilities) of a package) give [`Ask`]s; each
//! operation puts them in rows and says them in its own words.

use super::*;
use crate::registry::{HostGrants, LinkGrant};
use wyrm_core::decode::DecodeError;

/// One thing that code may do and a person must have seen.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Ask {
    /// An entry of a net list, with the component of the connection it is for.
    Network {
        entry: String,
        component: Option<String>,
    },
    /// Params of a connection that hold an address, each in words with its transport and port.
    MarkedParams(Vec<String>),
    /// Which params hold an address is not known, and why.
    MarksUnknown(String),
    /// Connections that name addresses which nobody here can tell, by their names.
    Untold(Vec<String>),
    /// The network of this host, for a process that has a net list of its own or none.
    HostNetwork {
        net_list: bool,
    },
    /// `<name>=<path>`: a serial port of a link.
    Serial(String),
    /// How many serial ports a package asks for, in the words of its capabilities.
    SerialPorts(String),
    Grant(LinkGrant),
    /// A grant of ADR 0085, in its words.
    Host(String),
    /// A directory of this host by its path, and whether it answers now.
    Directory {
        at: PathBuf,
        answers: bool,
    },
    /// The code, in words.
    OtherCode(String),
    /// Params that cannot be read.
    Unreadable(DecodeError),
    StoredData,
}

impl Ask {
    pub fn network(entry: impl Into<String>) -> Self {
        Self::Network {
            entry: entry.into(),
            component: None,
        }
    }

    pub fn of_host(host: &HostGrants) -> Vec<Self> {
        host.in_words().into_iter().map(Self::Host).collect()
    }

    pub fn words(&self) -> String {
        match self {
            Self::Network {
                entry,
                component: None,
            } => format!("network {entry}"),
            Self::Network {
                entry,
                component: Some(c),
            } => format!("network {entry} for component {c}"),
            Self::MarkedParams(names) => format!(
                "it may send to the address that a person enters in {}",
                names.join(", ")
            ),
            Self::MarksUnknown(e) => format!(
                "which params of a connection hold an address it may send to is not known: {e}"
            ),
            Self::Untold(names) => format!(
                "network: the addresses that its connections name, which are not listed here: {}",
                names.join(", ")
            ),
            Self::HostNetwork { net_list: true } => {
                "the network of this host: as a process the link is not limited by the broker, \
                 only its own code keeps to its net list"
                    .into()
            }
            Self::HostNetwork { net_list: false } => {
                "the network of this host: as a process the link has no net list. It may send \
                 to any address, also to those that came with an import"
                    .into()
            }
            Self::Serial(port) => format!("serial port {port}"),
            Self::SerialPorts(count) => count.clone(),
            Self::Grant(g) => format!("{} on {}", g.perm.name(), g.path),
            Self::Host(words) => words.clone(),
            Self::Directory { at, answers: true } => {
                format!("reading and writing {}", at.display())
            }
            Self::Directory { at, answers: false } => format!(
                "reading and writing {}, which does not answer now",
                at.display()
            ),
            Self::OtherCode(code) => format!("other code: {code}"),
            Self::Unreadable(e) => format!("params: {e}"),
            Self::StoredData => params_reach::DATA_ASK.into(),
        }
    }

    /// What it adds to a text that ends with `before`.
    fn after(&self, before: &Ask) -> String {
        match (before, self) {
            (
                Self::Network {
                    component: None, ..
                },
                Self::Network {
                    entry,
                    component: None,
                },
            ) => format!(", {entry}"),
            (Self::Serial(_), Self::Serial(port)) => format!(", {port}"),
            _ => format!("; {}", self.words()),
        }
    }
}

/// Whose an ask is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Owner {
    Package(String),
    Link(String),
    /// Neither: code that no link names.
    Nobody,
}

/// The asks that are read as one, of one owner.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Row {
    pub of: Owner,
    /// Not empty.
    asks: Vec<Ask>,
}

impl Row {
    pub fn asks(&self) -> &[Ask] {
        &self.asks
    }

    /// The row in words, without its owner.
    pub fn words(&self) -> String {
        let mut asks = self.asks.iter();
        let Some(mut before) = asks.next() else {
            return String::new();
        };
        let mut text = before.words();
        for a in asks {
            text.push_str(&a.after(before));
            before = a;
        }
        text
    }
}

/// The asks of one operation, in the order in which a person reads them.
#[derive(Debug, Default, Clone, PartialEq)]
pub(super) struct Asks(Vec<Row>);

impl Asks {
    /// Asks that are read as one; nothing for none.
    pub fn together(&mut self, of: &Owner, asks: impl IntoIterator<Item = Ask>) {
        let asks: Vec<Ask> = asks.into_iter().collect();
        if !asks.is_empty() {
            self.0.push(Row {
                of: of.clone(),
                asks,
            });
        }
    }

    /// Asks that are read one by one.
    pub fn each(&mut self, of: &Owner, asks: impl IntoIterator<Item = Ask>) {
        for a in asks {
            self.together(of, [a]);
        }
    }

    pub fn append(&mut self, more: Asks) {
        self.0.extend(more.0);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn rows(&self) -> &[Row] {
        &self.0
    }

    /// Each row in words, for an operation on one package or link, which its answer names.
    pub fn words(&self) -> Vec<String> {
        self.0.iter().map(Row::words).collect()
    }
}

/// Proof that the asks of an operation were answered. The steps that give rights take it. Its
/// field is private, and [`Asks::answer`] is the only way to one.
#[derive(Debug)]
pub(super) struct Accepted(());

/// What a new link gets of the host, after an answer.
#[derive(Debug)]
pub(super) struct GivenHost(HostGrants);

impl Accepted {
    /// With this answer a new link gets `host`.
    pub fn gives(&self, host: HostGrants) -> GivenHost {
        GivenHost(host)
    }
}

impl GivenHost {
    pub fn into_grants(self) -> HostGrants {
        self.0
    }
}

/// Proof of [`Asks::answer_rollback`] that nobody was asked: it opens no step that takes an
/// [`Accepted`].
#[derive(Debug)]
pub(super) struct Unasked(());

/// Who answers for what a rollback opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RollbackBy {
    /// Who asks for it, with `accept` or without.
    Person { accept: bool },
    /// The health check of an update, which has nobody to ask.
    HealthCheck,
}

/// With what a rollback goes on.
#[derive(Debug)]
pub(super) enum RollbackLeave {
    /// The asks were answered, or there were none.
    Answered(Accepted),
    /// There were asks and nobody to answer them. Each link comes back with the data it had
    /// before the update, and one whose data does not come back is held.
    DataComesBack(Unasked),
}

impl RollbackLeave {
    pub fn is_unasked(&self) -> bool {
        matches!(self, Self::DataComesBack(_))
    }
}

impl Asks {
    /// `Ok` when nothing is asked, with `accept` or without; else the asks that are not accepted.
    pub fn answer(self, accept: bool) -> Result<Accepted, Asks> {
        match accept || self.is_empty() {
            true => Ok(Accepted(())),
            false => Err(self),
        }
    }

    /// The answer for a rollback. A person answers as for any operation. The health check goes on
    /// unasked only when each link has a restore point to apply (`all_have_points`): what was
    /// entered under the version that is left goes with its data.
    pub fn answer_rollback(
        self,
        by: RollbackBy,
        all_have_points: bool,
    ) -> Result<RollbackLeave, Asks> {
        let accept = by == RollbackBy::Person { accept: true };
        self.answer(accept)
            .map(RollbackLeave::Answered)
            .or_else(|asks| match by {
                RollbackBy::HealthCheck if all_have_points => {
                    Ok(RollbackLeave::DataComesBack(Unasked(())))
                }
                RollbackBy::HealthCheck | RollbackBy::Person { .. } => Err(asks),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_health_check_goes_on_unasked_and_only_with_every_restore_point() {
        let some = || {
            let mut asks = Asks::default();
            asks.each(&Owner::Nobody, [Ask::StoredData]);
            asks
        };
        let person = |accept| RollbackBy::Person { accept };
        let unasked = |asks: Asks, by, points| {
            let leave = asks.answer_rollback(by, points).ok();
            leave.map(|l| l.is_unasked())
        };
        for points in [false, true] {
            assert_eq!(unasked(some(), person(true), points), Some(false));
            assert_eq!(unasked(some(), person(false), points), None);
            for by in [person(false), person(true), RollbackBy::HealthCheck] {
                assert_eq!(unasked(Asks::default(), by, points), Some(false));
            }
        }
        assert_eq!(unasked(some(), RollbackBy::HealthCheck, true), Some(true));
        assert_eq!(unasked(some(), RollbackBy::HealthCheck, false), None);
    }

    #[test]
    fn what_is_not_accepted_comes_back() {
        let mut asks = Asks::default();
        assert!(asks.clone().answer(false).is_ok());
        asks.each(&Owner::Nobody, [Ask::StoredData]);
        assert!(asks.clone().answer(true).is_ok());
        assert_eq!(asks.clone().answer(false).unwrap_err(), asks);
    }
}
