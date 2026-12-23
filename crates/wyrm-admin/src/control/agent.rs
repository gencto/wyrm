//! The agent link's signing key: its name, its secret, the keys links trust
//! for it, and the key dropped when its base changes.

use super::*;
use wyrm_core::decode::{DecodeError, Record};

/// Driver name of the AI agent link (ADR 0005): its signing key is a link
/// secret and every other link trusts it, capped at `write`.
pub const AGENT_DRIVER: &str = "agent";

/// The agent link's defaults (`links/agent` `AgentParams`): where its LLM API key goes, and
/// the secret that holds it.
const AGENT_API_BASE: &str = "https://api.anthropic.com";

const AGENT_API_KEY_REF: &str = "anthropic_api_key";

pub(super) const AGENT_KEY_REF: &str = "agent_key";

/// The params of an agent link the broker reads itself (the link reads all of them: `links/agent`
/// `AgentParams`), with that struct's defaults. A name the broker does not read is left; one of
/// the wrong type is refused with its name (the agent link refuses it too).
struct AgentRefs {
    /// Without a trailing `/`.
    api_base: String,
    api_key_ref: String,
    agent_key_ref: String,
    allowed_prefixes: Vec<String>,
}

impl AgentRefs {
    fn read(params: &Value) -> Result<Self, DecodeError> {
        let mut r = match params {
            Value::Null => Record::default(),
            v => Record::new(v.clone())?,
        };
        let api_base: String = r.or("api_base", AGENT_API_BASE.to_owned())?;
        Ok(Self {
            api_base: api_base.trim_end_matches('/').to_owned(),
            api_key_ref: r.or("api_key_ref", AGENT_API_KEY_REF.to_owned())?,
            agent_key_ref: r
                .opt::<String>("agent_key_ref")?
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| AGENT_KEY_REF.to_owned()),
            allowed_prefixes: r.or("allowed_prefixes", Vec::new())?,
        })
    }
}

fn agent_base(params: &Value) -> String {
    AgentRefs::read(params).map_or_else(|e| format!("({e})"), |r| r.api_base)
}

/// The secret names an agent link's API key may sit under that must go when
/// its params change from `old` to `new` (review AI-3): both `api_key_ref`
/// names when `api_base` or `api_key_ref` changes, none otherwise. Every
/// change of an agent's params goes through it: an edit and a restore.
/// Params that do not read count as a change and drop the default name too (fails closed).
pub(crate) fn agent_keys_to_drop(old: &Value, new: &Value) -> Vec<String> {
    let (new, old) = match (AgentRefs::read(new), AgentRefs::read(old)) {
        (Ok(new), Ok(old)) => (new, old),
        (new, old) => {
            let mut names = Vec::new();
            for n in [new, old]
                .into_iter()
                .flatten()
                .map(|r| r.api_key_ref)
                .chain([AGENT_API_KEY_REF.to_owned()])
            {
                if !names.contains(&n) {
                    names.push(n);
                }
            }
            return names;
        }
    };
    if old.api_base == new.api_base && new.api_key_ref == old.api_key_ref {
        return Vec::new();
    }
    if new.api_key_ref == old.api_key_ref {
        vec![new.api_key_ref]
    } else {
        vec![new.api_key_ref, old.api_key_ref]
    }
}

/// The agent's API key secret is never its signing key, nor a secret the broker makes for the
/// link (`.requester_key`, `.store_key`: names that start with `.`): the API key leaves the
/// broker, so whatever it names is sent to `api_base`.
pub(super) fn check_agent_refs(params: &Value) -> Result<(), LinkError> {
    let refs = AgentRefs::read(params).map_err(|e| LinkError::invalid_parameter(e.to_string()))?;
    let api_key_ref = refs.api_key_ref;
    if api_key_ref == refs.agent_key_ref {
        return Err(LinkError::invalid_parameter(
            "api_key_ref: not the secret of agent_key_ref (the API key is sent out)",
        ));
    }
    if api_key_ref.starts_with('.') {
        return Err(LinkError::invalid_parameter(
            "api_key_ref: not a secret the broker makes for the link (a name that starts with \
             '.'); the API key is sent out",
        ));
    }
    Ok(())
}

impl Control {
    /// The agent's LLM API key is entered for one `api_base` and one `api_key_ref`: a change of
    /// either drops the secrets both names held until someone enters the key again with
    /// ▸ Set Secret (security review AI-3: a `config` operator who cannot read `secrets.bin`
    /// pointed `api_base` at a host of their own and received the key; changing the name first
    /// and the host next, then the name back, must not keep it either).
    /// `Err` when a secret cannot be removed: the caller refuses the edit, so the key never
    /// stays with a new base (fails closed).
    pub(crate) fn drop_agent_key_on_new_base(
        &self,
        id: &str,
        old: &Value,
        new: &Value,
        sub: &str,
    ) -> Result<(), Error> {
        let base = agent_base(new);
        for n in agent_keys_to_drop(old, new) {
            if self.secrets.remove(id, &n)? {
                self.record(
                    sub,
                    AuditOp::SecretDropped,
                    id,
                    Status::Ok,
                    &format!(
                        "{n}: dropped before the params move to api_base {base}; \
                         enter the key again"
                    ),
                );
            }
        }
        Ok(())
    }

    /// Agent keys at `write`, each only under its link's `allowed_prefixes` and only for
    /// its subject `ai:<link>`.
    pub(super) fn agent_limited_keys(&self) -> Vec<wyrm_link_sdk::LimitedKey> {
        self.agent_keys_with_prefixes()
            .into_iter()
            .map(|(id, key, prefixes)| wyrm_link_sdk::LimitedKey {
                key,
                cap: Perm::Write,
                scopes: prefixes
                    .iter()
                    .map(|s| s.trim_end_matches('/').to_owned())
                    .collect(),
                // the one subject the agent link signs its own requests with
                subject: wyrm_link_sdk::Subject::Is(format!("ai:{id}")),
            })
            .collect()
    }

    /// Agent keys as the flow engine trusts them (ADR 0049, amendment 3): at `read` on the
    /// flows their `allowed_prefixes` hold and the two engine actions a proposal needs, the
    /// scopes the agent link signs its own tokens for ([`wyrm_link_sdk::agent`]). Every change
    /// of a flow needs a person's token.
    pub fn agent_flow_keys(&self) -> Vec<wyrm_link_sdk::LimitedKey> {
        let site = &self.cfg.site;
        self.agent_keys_with_prefixes()
            .into_iter()
            .filter_map(|(id, key, p)| wyrm_link_sdk::agent::flow_key(key, site, &id, &p))
            .collect()
    }

    /// Every agent link that has a key: its id, the key and its `allowed_prefixes`.
    fn agent_keys_with_prefixes(&self) -> Vec<(String, VerifyingKey, Vec<String>)> {
        self.registry()
            .links
            .values()
            .filter(|d| d.driver == AGENT_DRIVER)
            .filter_map(|d| {
                let key = self.agent_key_of(d)?;
                // params that do not read give the key no prefix: it reaches nothing
                let prefixes = match AgentRefs::read(&decode_params(&d.params)) {
                    Ok(r) => r.allowed_prefixes,
                    Err(e) => {
                        warn!(link = %d.id, "agent params: {e}; its key reaches nothing");
                        Vec::new()
                    }
                };
                Some((d.id.clone(), key, prefixes))
            })
            .collect()
    }

    /// Name of the secret that holds an agent link's signing key.
    /// Params that do not read (refused at add and edit) name the default secret.
    fn agent_key_name(def: &LinkDef) -> String {
        match AgentRefs::read(&decode_params(&def.params)) {
            Ok(r) => r.agent_key_ref,
            Err(e) => {
                warn!(link = %def.id, "agent params: {e}");
                AGENT_KEY_REF.to_owned()
            }
        }
    }

    fn agent_key_of(&self, d: &LinkDef) -> Option<VerifyingKey> {
        let secrets = self.secrets.for_link(&d.id);
        let raw = secrets.get(&Self::agent_key_name(d))?;
        let seed: [u8; 32] = match raw.len() {
            32 => raw[..].try_into().ok()?,
            _ => hex::decode(std::str::from_utf8(raw).ok()?.trim())
                .ok()?
                .try_into()
                .ok()?,
        };
        Some(ed25519_dalek::SigningKey::from_bytes(&seed).verifying_key())
    }

    /// Verifying keys of the agent links (driver `agent`) that have one.
    pub fn agent_keys(&self) -> Vec<VerifyingKey> {
        self.registry()
            .links
            .values()
            .filter(|d| d.driver == AGENT_DRIVER)
            .filter_map(|d| self.agent_key_of(d))
            .collect()
    }

    /// An agent link gets its signing key as a link secret (never in params
    /// or the tree); created once, kept across restarts.
    pub(super) fn ensure_agent_key(&self, def: &LinkDef) -> Result<bool, Error> {
        if def.driver != AGENT_DRIVER {
            return Ok(false);
        }
        let name = Self::agent_key_name(def);
        if self.secrets.names(&def.id).contains(&name) {
            return Ok(false);
        }
        let mut seed = zeroize::Zeroizing::new([0u8; 32]);
        wyrm_core::rand::fill(&mut seed[..]).map_err(|e| e.to_string())?;
        self.secrets.set(&def.id, &name, &seed[..])?;
        info!(link = %def.id, "agent signing key created");
        Ok(true)
    }
}

impl Admin {
    /// An agent key changed: links must reload their trust list.
    pub(super) fn reload_if_agent(&self, id: &str) {
        if self
            .ctl
            .registry()
            .links
            .get(id)
            .is_some_and(|d| d.driver == AGENT_DRIVER)
        {
            self.ctl.schedule_reload(Rebuild::AgentKey, id);
        }
    }
}
