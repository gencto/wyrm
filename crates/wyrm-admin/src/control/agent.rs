//! The agent link's signing key: its name, its secret, the keys links trust
//! for it, and the key dropped when its base changes.

use super::*;

/// Driver name of the AI agent link (ADR 0005): its signing key is a link
/// secret and every other link trusts it, capped at `write`.
pub const AGENT_DRIVER: &str = "agent";

/// The agent link's defaults (`links/agent` `AgentParams`): where its LLM API key goes, and
/// the secret that holds it.
const AGENT_API_BASE: &str = "https://api.anthropic.com";

const AGENT_API_KEY_REF: &str = "anthropic_api_key";

pub(super) const AGENT_KEY_REF: &str = "agent_key";

fn agent_text(v: &Value, k: &str, d: &str) -> String {
    match v {
        Value::Map(m) => match m.get(k) {
            Some(Value::Str(s)) => s.trim_end_matches('/').to_owned(),
            _ => d.to_owned(),
        },
        _ => d.to_owned(),
    }
}

fn agent_base(params: &Value) -> String {
    agent_text(params, "api_base", AGENT_API_BASE)
}

/// The secret names an agent link's API key may sit under that must go when
/// its params change from `old` to `new` (review AI-3): both `api_key_ref`
/// names when `api_base` or `api_key_ref` changes, none otherwise. Every
/// change of an agent's params goes through it: an edit and a restore.
pub(crate) fn agent_keys_to_drop(old: &Value, new: &Value) -> Vec<String> {
    let name = agent_text(new, "api_key_ref", AGENT_API_KEY_REF);
    let old_name = agent_text(old, "api_key_ref", AGENT_API_KEY_REF);
    if agent_base(old) == agent_base(new) && name == old_name {
        return Vec::new();
    }
    if name == old_name {
        vec![name]
    } else {
        vec![name, old_name]
    }
}

/// The agent's API key secret is never its signing key, nor a secret the broker makes for the
/// link (`.requester_key`, `.store_key`: names that start with `.`): the API key leaves the
/// broker, so whatever it names is sent to `api_base`.
pub(super) fn check_agent_refs(params: &Value) -> Result<(), LinkError> {
    let name = |k: &str, d: &str| match params {
        Value::Map(m) => match m.get(k) {
            Some(Value::Str(s)) => s.clone(),
            _ => d.to_owned(),
        },
        _ => d.to_owned(),
    };
    let api_key_ref = name("api_key_ref", AGENT_API_KEY_REF);
    if api_key_ref == name("agent_key_ref", AGENT_KEY_REF) {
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

    /// Agent keys at `write`, each only under its link's `allowed_prefixes`.
    pub(super) fn agent_limited_keys(&self) -> Vec<wyrm_link_sdk::LimitedKey> {
        let reg = self.registry();
        reg.links
            .values()
            .filter(|d| d.driver == AGENT_DRIVER)
            .filter_map(|d| {
                let key = self.agent_key_of(d)?;
                let scopes = match decode_params(&d.params) {
                    Value::Map(m) => match m.get("allowed_prefixes") {
                        Some(Value::Array(a)) => a
                            .iter()
                            .filter_map(|v| match v {
                                Value::Str(s) => Some(s.trim_end_matches('/').to_owned()),
                                _ => None,
                            })
                            .collect(),
                        _ => Vec::new(),
                    },
                    _ => Vec::new(),
                };
                Some(wyrm_link_sdk::LimitedKey {
                    key,
                    cap: Perm::Write,
                    scopes,
                    subject: None,
                })
            })
            .collect()
    }

    /// Name of the secret that holds an agent link's signing key.
    fn agent_key_name(def: &LinkDef) -> String {
        match decode_params(&def.params) {
            Value::Map(m) => match m.get("agent_key_ref") {
                Some(Value::Str(s)) if !s.is_empty() => s.clone(),
                _ => "agent_key".into(),
            },
            _ => "agent_key".into(),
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
            self.ctl.schedule_reload();
        }
    }
}
