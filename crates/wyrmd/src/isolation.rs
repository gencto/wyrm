//! `link_isolation` of `wyrmd.json5` on this host (ADR 0085): what the kernel offers, the
//! program that becomes a process link, and the places only the broker reads.

use crate::{Config, Error};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use wyrm_admin::isolation::{self, Isolation, Kernel, Level, Protected};
use wyrm_admin::release::{self, Layout};

/// `link_isolation` in `wyrmd.json5`: there only, no action changes it.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkIsolationSection {
    /// `best_effort` (default), `required` or `off`; another name refuses the file.
    #[serde(default, with = "wyrm_core::named::serde")]
    pub mode: isolation::Mode,
    /// More directories (read and write) of one link, by link id.
    #[serde(default)]
    pub extra: BTreeMap<String, Vec<PathBuf>>,
}

impl LinkIsolationSection {
    /// The working directory of a link is not the broker's: a relative path says nothing.
    pub(super) fn validate(&self) -> Result<(), Error> {
        for (id, dirs) in &self.extra {
            if let Some(d) = dirs.iter().find(|d| !d.is_absolute()) {
                let d = d.display();
                return Err(format!("link_isolation.extra.{id}: {d}: not an absolute path").into());
            }
        }
        Ok(())
    }
}

/// The isolation of the links of `cfg` whose drivers `link_exe` hosts.
pub(super) fn of_host(cfg: &Config, link_exe: &Path) -> Isolation {
    let launcher = launcher(link_exe);
    let kernel = isolation::probe(&launcher);
    Isolation {
        mode: cfg.link_isolation.mode,
        extra: cfg.link_isolation.extra.clone(),
        // a program that does not answer is not one that becomes a link (a test's)
        launcher: (!matches!(kernel, Kernel::NotAsked(_))).then_some(launcher),
        kernel,
        protected: protected(cfg, link_exe),
        config_dir: cfg
            .config_file
            .as_deref()
            .and_then(|f| Some(isolation::resolved(f).parent()?.to_owned())),
    }
}

/// The running file of this broker, also when an update replaced it on disk.
fn launcher(link_exe: &Path) -> PathBuf {
    const OWN: &str = "/proc/self/exe";
    let own = std::env::current_exe().and_then(|e| e.canonicalize());
    let same = own.is_ok_and(|o| link_exe.canonicalize().is_ok_and(|l| l == o));
    if cfg!(target_os = "linux") && same {
        return OWN.into();
    }
    link_exe.to_owned()
}

/// Beside `data_dir`: the secrets `cfg` names and what the broker starts from.
fn protected(cfg: &Config, link_exe: &Path) -> Vec<Protected> {
    let mut files: Vec<&Path> = Vec::new();
    files.extend(cfg.config_file.as_deref());
    files.extend(cfg.peers.upstream.iter().map(|u| u.key.as_path()));
    if let Some(g) = &cfg.gateway {
        files.extend(g.tls_key.as_deref());
        files.extend(g.setup_file.as_deref());
        for m in g.sign_in.iter().flat_map(|s| &s.methods) {
            files.extend(m.client_secret_file.as_deref());
            files.extend(m.bind_password_file.as_deref());
        }
    }
    let mut trees: Vec<PathBuf> = cfg.state_anchor_dir.iter().cloned().collect();
    // the versions a broker that updates itself starts from
    if let Ok(l) = Layout::of_broker(link_exe, &release::identity().version) {
        trees.push(l.prefix);
    }
    let file = |p: &Path| Protected {
        path: p.to_owned(),
        tree: false,
    };
    let tree = |path| Protected { path, tree: true };
    let files = files.into_iter().map(file);
    files.chain(trees.into_iter().map(tree)).collect()
}

/// The log line of a start: a warning when links run as the broker's user or can cut files.
pub(super) fn say(iso: &Isolation) {
    match iso.level() {
        Level::Confined | Level::Files => tracing::info!("{}", iso.line()),
        Level::Partial | Level::None => tracing::warn!("{}", iso.line()),
    }
}

/// The lines of `wyrmd check`: the host's, and one per link of the file that does not get
/// what it asks for. `Err` with `mode: "required"` when a link would not start; `state`: the
/// check of a self-update, which only says so (ADR 0048).
pub(super) fn check(cfg: &Config, link_exe: &Path, state: bool) -> Result<Vec<String>, Error> {
    let iso = of_host(cfg, link_exe);
    let mut lines = vec![iso.line()];
    let mut held = cfg.link_isolation.mode != isolation::Mode::Required || iso.level().holds();
    for c in
        wyrm_admin::control::check_isolation(&iso, &cfg.data_dir, link_exe, &cfg.config_links())
    {
        held &= !c.refused;
        lines.extend(c.lines);
    }
    if !held && !state {
        return Err(format!(
            "link_isolation.mode is required, and process links would not start: {}",
            lines.join("; ")
        )
        .into());
    }
    Ok(lines)
}
