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
    /// Params of a connection that hold the path of a serial port, each in words.
    MarkedPorts(Vec<String>),
    /// Which params hold an address is not known, and why.
    MarksUnknown(String),
    /// The same for the path of a serial port, of a package that asks for serial ports.
    PortMarksUnknown(String),
    /// Connections that name addresses which nobody here can tell, by their names.
    Untold(Vec<String>),
    /// The same for serial ports, on a package that asks for them.
    UntoldPorts(Vec<String>),
    /// The network of this host, for a process that has a net list of its own or none.
    HostNetwork {
        net_list: bool,
    },
    /// `<name>=<path>`: a serial port of a link; `<path>`: one entered in a connection.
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
            Self::MarkedPorts(names) => format!(
                "each connection may open the serial port that a person enters in {}",
                names.join(", ")
            ),
            Self::PortMarksUnknown(e) => format!(
                "which params of a connection hold a serial port it may open is not known: {e}"
            ),
            Self::MarksUnknown(e) => format!(
                "which params of a connection hold an address it may send to is not known: {e}"
            ),
            Self::Untold(names) => format!(
                "network: the addresses that its connections name, which are not listed here: {}",
                names.join(", ")
            ),
            Self::UntoldPorts(names) => format!(
                "serial ports: those that its connections name, which are not listed here: {}",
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
    /// Neither: code that no link names, or the whole broker.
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
pub(super) struct Asks {
    rows: Vec<Row>,
    /// Answered before this operation by who made the image ([`Asks::by_image`]).
    by_image: Vec<Row>,
}

impl Asks {
    /// Asks that are read as one; nothing for none.
    pub fn together(&mut self, of: &Owner, asks: impl IntoIterator<Item = Ask>) {
        let asks: Vec<Ask> = asks.into_iter().collect();
        if !asks.is_empty() {
            self.rows.push(Row {
                of: of.clone(),
                asks,
            });
        }
    }

    /// Asks that need no answer now: who made the image that this broker started from
    /// ([`Trust::Image`]) chose the package for what it reaches. They are not in the words of a
    /// refusal, and the answer covers them.
    pub fn by_image(&mut self, of: &Owner, asks: impl IntoIterator<Item = Ask>) {
        self.by_image.extend(asks.into_iter().map(|a| Row {
            of: of.clone(),
            asks: vec![a],
        }));
    }

    /// Asks that are read one by one.
    pub fn each(&mut self, of: &Owner, asks: impl IntoIterator<Item = Ask>) {
        for a in asks {
            self.together(of, [a]);
        }
    }

    /// These, with the rows of each owner in `made` as [`Asks::by_image`].
    pub fn made_by_image(mut self, made: impl Fn(&Owner) -> bool) -> Self {
        let (by_image, rows) = self.rows.into_iter().partition(|r| made(&r.of));
        self.rows = rows;
        self.by_image.extend::<Vec<Row>>(by_image);
        self
    }

    pub fn append(&mut self, more: Asks) {
        self.rows.extend(more.rows);
        self.by_image.extend(more.by_image);
    }

    /// Nothing needs an answer.
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Each row in words, for an operation on one package or link, which its answer names.
    pub fn words(&self) -> Vec<String> {
        self.rows.iter().map(Row::words).collect()
    }

    fn has(&self, of: &Owner, ask: &Ask) -> bool {
        let mut rows = self.rows.iter().chain(&self.by_image);
        rows.any(|r| r.of == *of && r.asks.contains(ask))
    }
}

/// Proof that the asks of an operation were answered, with those asks. Its fields are private, and
/// [`Asks::answer`] is the only way to one.
#[derive(Debug)]
pub(super) struct Accepted {
    /// The package or link of the operation.
    of: Owner,
    asks: Asks,
}

/// What a new link gets, after an answer.
#[derive(Debug)]
pub(super) struct Given {
    of: Owner,
    rights: LinkRights,
}

/// What a link has: of the host, and its requester grants.
#[derive(Debug, Default)]
pub(super) struct LinkRights {
    pub host: HostGrants,
    pub grants: Vec<LinkGrant>,
}

impl LinkRights {
    /// These and `more`: of two grants on one path the higher.
    pub fn and(mut self, more: Self) -> Self {
        for g in more.grants {
            match self.grants.iter_mut().find(|had| had.path == g.path) {
                Some(had) if had.perm >= g.perm => {}
                Some(had) => *had = g,
                None => self.grants.push(g),
            }
        }
        Self {
            host: self.host.with(&more.host),
            grants: self.grants,
        }
    }
}

impl Accepted {
    /// With this answer a new link gets `rights`, which are in the asks of `of`: its own, or those
    /// of the package it runs.
    pub fn gives(&self, of: &Owner, rights: LinkRights) -> Result<Given, LinkError> {
        self.covers(of, &Ask::of_host(&rights.host))?;
        let grants: Vec<Ask> = rights.grants.iter().cloned().map(Ask::Grant).collect();
        self.covers(of, &grants)?;
        Ok(Given {
            of: self.of.clone(),
            rights,
        })
    }

    /// `asks`, which a step opens for `of`, are among those that were answered for it. An error is
    /// a fault of the operation: it gives more than it asked for, and the step gives nothing.
    pub fn covers<'a>(
        &self,
        of: &Owner,
        asks: impl IntoIterator<Item = &'a Ask>,
    ) -> Result<(), LinkError> {
        match asks.into_iter().find(|a| !self.asks.has(of, a)) {
            None => Ok(()),
            Some(a) => Err(LinkError::internal(format!(
                "nothing is given: the answer was not for {}",
                a.words()
            ))),
        }
    }

    /// A step for `of` takes the answer of an operation on `of`.
    pub fn check(&self, of: &Owner) {
        debug_assert_eq!(&self.of, of, "an answer for something else");
    }
}

impl Given {
    pub fn into_rights(self) -> LinkRights {
        self.rights
    }

    /// It is for the new link `id` on `driver`: the operation was on that link or on the package
    /// that it runs.
    pub fn check(&self, id: &str, driver: &str) {
        let same = match &self.of {
            Owner::Package(name) => {
                driver.strip_prefix(packages::DRIVER_PREFIX) == Some(name.as_str())
            }
            Owner::Link(link) => link == id,
            Owner::Nobody => false,
        };
        debug_assert!(same, "an answer for {:?}, not for link {id}", self.of);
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

    /// [`Accepted::check`] of the answer, when there is one.
    pub fn check(&self, of: &Owner) {
        if let Self::Answered(accepted) = self {
            accepted.check(of);
        }
    }
}

impl Asks {
    /// The answer to the asks of an operation on `of`: `Ok` when nothing is asked, with `accept`
    /// or without; else the asks that are not accepted.
    pub fn answer(self, of: Owner, accept: bool) -> Result<Accepted, Asks> {
        match accept || self.is_empty() {
            true => Ok(Accepted { of, asks: self }),
            false => Err(self),
        }
    }

    /// The answer for a rollback. A person answers as for any operation, so what is asked is told
    /// also with `accept`. The health check never accepts: with something to ask it goes on
    /// unasked, and only when each link has a restore point to apply (`all_have_points`): what
    /// was entered under the version that is left goes with its data.
    pub fn answer_rollback(
        self,
        of: Owner,
        by: RollbackBy,
        all_have_points: bool,
    ) -> Result<RollbackLeave, Asks> {
        match by {
            RollbackBy::Person { accept } => self.answer(of, accept).map(RollbackLeave::Answered),
            RollbackBy::HealthCheck => match self.answer(of, false) {
                Ok(nothing_asked) => Ok(RollbackLeave::Answered(nothing_asked)),
                Err(_) if all_have_points => Ok(RollbackLeave::DataComesBack(Unasked(()))),
                Err(asks) => Err(asks),
            },
        }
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
            let leave = asks.answer_rollback(Owner::Nobody, by, points).ok();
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
        assert!(asks.clone().answer(Owner::Nobody, false).is_ok());
        asks.each(&Owner::Nobody, [Ask::StoredData]);
        assert!(asks.clone().answer(Owner::Nobody, true).is_ok());
        assert_eq!(asks.clone().answer(Owner::Nobody, false).unwrap_err(), asks);
    }

    #[test]
    fn an_answer_is_for_the_link_or_for_its_package() {
        let given = |of| {
            let accepted = Asks::default().answer(of, false).unwrap();
            accepted
                .gives(&Owner::Nobody, LinkRights::default())
                .unwrap()
        };
        given(Owner::Link("a".into())).check("a", "localfs");
        given(Owner::Package("p".into())).check("b", "pkg:p");
    }

    #[test]
    fn an_answer_is_for_what_was_asked_of_each() {
        let [a, b, p] = ["a", "b", "p"].map(|n| Owner::Link(n.into()));
        let host = |listen, serial_ports| HostGrants {
            listen,
            serial_ports,
            ..HostGrants::default()
        };
        let mut asks = Asks::default();
        asks.together(&a, ["one:1", "two:2"].map(Ask::network));
        asks.each(&b, Ask::of_host(&host(true, false)));
        asks.by_image(&p, Ask::of_host(&host(false, true)));
        assert_eq!(asks.words().len(), 2, "the image's needs no answer");
        let accepted = asks.answer(p.clone(), true).unwrap();
        let covers = |of, ask: &str| accepted.covers(of, &[Ask::network(ask)]).is_ok();
        assert!(covers(&a, "one:1") && covers(&a, "two:2"));
        assert!(!covers(&a, "three:3") && !covers(&b, "one:1"));
        let of_host = |listen, serial_ports| LinkRights {
            host: host(listen, serial_ports),
            grants: Vec::new(),
        };
        assert!(accepted.gives(&b, of_host(true, false)).is_ok());
        assert!(accepted.gives(&p, of_host(false, true)).is_ok());
        assert!(accepted.gives(&b, of_host(true, true)).is_err());
        assert!(accepted.gives(&a, of_host(true, false)).is_err());

        let mut only = Asks::default();
        only.by_image(&p, Ask::of_host(&host(true, false)));
        let accepted = only.answer(p.clone(), false).unwrap();
        assert!(accepted.gives(&p, of_host(true, false)).is_ok());
        let more = LinkRights {
            grants: vec![LinkGrant::new(
                "wy/{site}/downstream/x",
                wyrm_core::Perm::Read,
            )],
            ..of_host(true, false)
        };
        assert!(accepted.gives(&p, more).is_err());
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "an answer for something else")]
    fn an_answer_for_another_link_is_refused() {
        let accepted = Asks::default().answer(Owner::Link("a".into()), false);
        accepted.unwrap().check(&Owner::Link("b".into()));
    }
}
