//! What a definition of a link must hold, whoever brings it (ADR 0087 §6): [`Definition::check`].

use super::agent::check_agent_refs;
use super::*;
use crate::registry::{GrantError, LinkGrant, LinkIdError};
use crate::secrets::SecretInParams;

/// A definition of a link before it is one of the broker's.
pub(super) struct Definition<'a> {
    pub id: &'a str,
    pub driver: &'a str,
    pub mode: Mode,
    pub params: &'a Value,
    /// The installed package that `driver` names.
    pub package: Option<&'a PackageDef>,
    /// Those that come with it.
    pub grants: &'a [LinkGrant],
}

/// Where a definition is from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Against {
    /// An install.
    New,
    /// New params of a link that is here.
    Edit,
    /// A certificate of the broker's CA that becomes an external link.
    Certificate,
    /// The backup of a link, over the link that is here or as a new one.
    Backup,
    /// `links` of `wyrmd.json5`.
    File,
}

/// One thing that a definition must hold.
#[derive(Clone, Copy)]
enum Rule {
    /// It runs as its package does.
    PackageMode,
    /// A new link may have the id.
    NewId,
    NoSite,
    NoLink,
    NoOperator,
    NoSecret,
    /// The build has the driver of a link that runs here on no package.
    BuiltIn,
    /// A process has a listener to come to.
    Listener,
    /// An agent does not run elsewhere.
    AgentMode,
    AgentRefs,
    /// The driver of the build takes the params.
    Params,
    Grants,
}

impl Against {
    /// What is checked, in the order in which it is told.
    fn rules(self) -> &'static [Rule] {
        use Rule::*;
        match self {
            Against::New => &[
                PackageMode,
                NewId,
                NoSite,
                NoLink,
                NoSecret,
                BuiltIn,
                Listener,
                AgentMode,
                AgentRefs,
                NoOperator,
            ],
            Against::Edit => &[NoSecret, AgentRefs],
            Against::Certificate => &[NoLink, NoSite, NoSecret],
            Against::Backup => &[
                NoSecret, AgentRefs, BuiltIn, Params, Grants, NoSite, NoOperator,
            ],
            Against::File => &[Listener, AgentMode, NoSecret, Params],
        }
    }
}

/// What a definition is checked with.
pub(super) struct Here<'a> {
    pub host: &'a dyn EmbeddedHost,
    /// There is a `tls/` listener for process links.
    pub listener: bool,
    /// Who has which id. `wyrmd.json5` is checked before there is one, and for no id.
    pub ids: Option<&'a Control>,
}

impl<'a> From<&'a Control> for Here<'a> {
    fn from(ctl: &'a Control) -> Self {
        Here {
            host: &*ctl.host,
            listener: ctl.cfg.link_endpoint.is_some(),
            ids: Some(ctl),
        }
    }
}

/// What a definition does not hold. The text is that of an install; [`Against::Certificate`],
/// [`Against::Backup`] and [`Against::File`] have their own for some.
#[derive(Debug, thiserror::Error)]
pub(super) enum DefinitionError {
    #[error("package {name} runs as {} links", .kind.name())]
    PackageMode { name: String, kind: PackageKind },
    #[error(transparent)]
    Id(LinkIdError),
    #[error("link id {0:?} is a downstream site (downstream/{0} is its broker node)")]
    Site(String),
    #[error("link {0} exists")]
    Link(String),
    #[error("id is an operator CN")]
    Operator,
    #[error(transparent)]
    Secret(SecretInParams),
    #[error("driver {} is not compiled in", wyrm_core::named::shown(.0))]
    BuiltIn(String),
    #[error("process mode needs a tls/ listener")]
    Listener,
    #[error(
        "an agent link runs embedded or as a supervised process: its key is trusted by every link"
    )]
    AgentMode,
    #[error("{}", .0.message)]
    AgentRefs(LinkError),
    #[error("{0}")]
    Params(LinkError),
    #[error(transparent)]
    Grant(GrantError),
}

impl From<DefinitionError> for LinkError {
    fn from(e: DefinitionError) -> Self {
        match e {
            DefinitionError::Id(e) => e.into(),
            DefinitionError::AgentRefs(e) | DefinitionError::Params(e) => e,
            DefinitionError::Listener => LinkError::not_supported(e.to_string()),
            e => LinkError::invalid_parameter(e.to_string()),
        }
    }
}

/// A definition that holds what it must; its code has yet to take the params ([`Self::takes`]).
pub(super) struct Checked {
    /// The driver, when its code runs in the broker.
    runs_here: Option<String>,
}

impl Checked {
    /// The code of the link takes `params`, and they name no directory that only the broker
    /// reads, with `host` granted. A process parses its own. It looks at files: for
    /// [`Control::looks`].
    pub(super) fn takes(
        &self,
        ctl: &Control,
        host: &HostGrants,
        params: &Value,
    ) -> Result<(), LinkError> {
        if let Some(driver) = &self.runs_here {
            ctl.host.validate(driver, params)?;
            ctl.host.components_fit(driver, params)?;
        }
        ctl.check_roots(host, params)
    }
}

impl Definition<'_> {
    /// The definition holds what one of `against` must: the first rule that it does not is told.
    /// Nothing is changed and no file is read.
    pub(super) fn check(
        &self,
        here: &Here<'_>,
        against: Against,
    ) -> Result<Checked, DefinitionError> {
        for rule in against.rules() {
            self.holds(*rule, here, against)?;
        }
        let process = self.package.is_some_and(|p| p.kind == PackageKind::Process);
        let runs_here = self.mode != Mode::External && !process;
        Ok(Checked {
            runs_here: runs_here.then(|| self.driver.to_owned()),
        })
    }

    fn holds(&self, rule: Rule, here: &Here<'_>, against: Against) -> Result<(), DefinitionError> {
        use DefinitionError as E;
        let (id, agent) = (|| self.id.to_owned(), self.driver == AGENT_DRIVER);
        let built_in = || here.host.drivers().contains(&self.driver);
        let elsewhere = self.mode == Mode::External;
        let packaged = self.driver.starts_with(packages::DRIVER_PREFIX);
        let refused = match rule {
            Rule::PackageMode => match self.package {
                Some(p) if p.kind.mode() != self.mode => Some(E::PackageMode {
                    name: p.name.clone(),
                    kind: p.kind,
                }),
                _ => None,
            },
            Rule::NewId => crate::registry::validate_new_link_id(self.id)
                .err()
                .map(E::Id),
            Rule::NoSite => here
                .ids
                .is_some_and(|c| c.peers().downstream.iter().any(|d| d == self.id))
                .then(|| E::Site(id())),
            // the registry as it is: `apply` drops the snapshot, under the lock of the store
            Rule::NoLink => here
                .ids
                .is_some_and(|c| c.snapshot().links.contains_key(self.id))
                .then(|| E::Link(id())),
            Rule::NoOperator => here
                .ids
                .is_some_and(|c| c.cfg.operators.iter().any(|o| o == self.id))
                .then_some(E::Operator),
            Rule::NoSecret => {
                let at = match against {
                    Against::File => format!("links.{}.params", self.id),
                    _ => "params".to_owned(),
                };
                crate::secrets::lint_params(self.params, &at)
                    .err()
                    .map(E::Secret)
            }
            Rule::BuiltIn => {
                (!elsewhere && !packaged && !built_in()).then(|| E::BuiltIn(self.driver.to_owned()))
            }
            Rule::Listener => (self.mode == Mode::Process && !here.listener).then_some(E::Listener),
            Rule::AgentMode => (agent && elsewhere).then_some(E::AgentMode),
            Rule::AgentRefs if agent => check_agent_refs(self.params).err().map(E::AgentRefs),
            Rule::AgentRefs => None,
            // any other driver is of a package, which checks the params where it starts, or is
            // not here
            Rule::Params if !elsewhere && !packaged && built_in() => here
                .host
                .validate(self.driver, self.params)
                .err()
                .map(E::Params),
            Rule::Params => None,
            Rule::Grants => self
                .grants
                .iter()
                .find_map(|g| crate::registry::check_grant(&g.path, g.perm).err())
                .map(E::Grant),
        };
        refused.map_or(Ok(()), Err)
    }
}
