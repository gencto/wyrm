//! Consent (ADR 0087 §1): what code may do and a person must have seen, as values. The readers
//! ([`ParamsReach`], [`HostGrants`](crate::registry::HostGrants), the
//! [`Capabilities`](wyrm_link_sdk::package::Capabilities) of a package) give [`Ask`]s; each
//! operation puts them in rows and says them in its own words.

use super::*;
use crate::registry::LinkGrant;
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

    pub fn of_host(host: &crate::registry::HostGrants) -> Vec<Self> {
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
