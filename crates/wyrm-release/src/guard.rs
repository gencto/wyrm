//! `update.json`, the guard stamp and `wyrmd update-guard`: the trial of a
//! new version and the way back.

use super::*;

wyrm_core::name_enum! {
    /// Where one update of the broker is (`update.json` `state`; kept by its name).
    /// A file with another name does not load: the guard then lets the current
    /// version start, as it does without a file.
    #[derive(Default)]
    pub enum UpdateState as "broker update state" {
        /// The new version proves itself. (The default only fills
        /// `..Default::default()`: every file written names its state.)
        #[default]
        Trial => "trial",
        Confirmed => "confirmed",
        RolledBack => "rolled_back",
        /// It could not be rolled back; the new version runs unproven.
        Failed => "failed",
    }
}

wyrm_core::name_enum! {
    /// Which broker of a pair updated (`update.json` `role`; kept by its name).
    pub enum UpdateRole as "broker update role" {
        Active => "active",
        /// The broker updated while it follows.
        Standby => "standby",
    }
}

/// `s` is an `https://` URL ([`wyrm_core::weburl`]).
pub(super) fn https_url(s: &str) -> bool {
    wyrm_core::weburl::HttpUrl::parse(s, wyrm_core::weburl::SchemeCase::Lower).is_ok_and(|u| u.tls)
}

/// `data_dir/update.json`: one update of the broker, from the moment the old
/// version commits to it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateFile {
    pub from: String,
    pub to: String,
    pub state: UpdateState,
    /// Starts of the new version in its trial, counted by the guard that
    /// lets each one go on (a binary that cannot start is counted too).
    #[serde(default)]
    pub attempts: u32,
    /// Seconds the new version has to prove itself, from its first start.
    #[serde(default)]
    pub trial_s: u64,
    /// Seconds the new version has run in its trial, written by it as it
    /// runs. The trial ends when this reaches `trial_s`: time the host was
    /// off, or the broker was down, is not part of a trial.
    #[serde(default)]
    pub ran_s: u64,
    /// Unix seconds at which the trial ends if the version keeps running:
    /// an estimate for people, set at each start. Nothing is decided by it.
    #[serde(default)]
    pub deadline: u64,
    /// The control-plane stores (names of `schemas`) that existed when the
    /// update began: a store that did not is moved aside by a rollback,
    /// not restored.
    #[serde(default)]
    pub stores: Vec<String>,
    /// After a rollback, or one that could not be done: starts the guard
    /// let through before the version that is current came up once.
    #[serde(default)]
    pub starts: u32,
    /// The version that is current after a rollback came up: the guard
    /// leaves `current` alone from then on.
    #[serde(default)]
    pub settled: bool,
    /// Starts at which the clock was past `keep_until` (see
    /// [`UpdateFile::expire`]).
    #[serde(default)]
    pub expired_starts: u32,
    /// The pre-update backup: its job id, file name in `data_dir/backups`
    /// and SHA-256. Empty on a standby (it follows; it has nothing to
    /// restore).
    #[serde(default)]
    pub backup_id: String,
    #[serde(default)]
    pub backup: String,
    #[serde(default)]
    pub backup_sha256: String,
    #[serde(default)]
    pub from_schemas: BTreeMap<String, u32>,
    #[serde(default)]
    pub to_schemas: BTreeMap<String, u32>,
    /// Links that were connected when the update began: the new version
    /// must have them back.
    #[serde(default)]
    pub links: Vec<String>,
    /// The broker's own apps (`scheduler`, `dql`, `alarm`) that ran then: they are back, too,
    /// when they are on. `None`: written by a version that did not note them (0.4.3).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apps: Option<Vec<String>>,
    /// Who asked for it.
    #[serde(default)]
    pub by: String,
    /// Unix seconds: the old version stopped for it.
    #[serde(default)]
    pub started: u64,
    /// Why the new version gave its trial up (it then exits with
    /// [`TRIAL_EXIT`]); empty otherwise.
    #[serde(default)]
    pub failed: String,
    /// Who asked for a rollback of a confirmed update
    /// (`sys/~act/rollback_update`); the guard does it at the next start.
    #[serde(default)]
    pub rollback: String,
    /// Why it was rolled back, or could not be.
    #[serde(default)]
    pub reason: String,
    /// Unix seconds: confirmed or rolled back.
    #[serde(default)]
    pub ended: u64,
    /// Unix seconds: until then a confirmed update can be rolled back (the
    /// old version and the pre-update backup are kept).
    #[serde(default)]
    pub keep_until: u64,
    /// The control plane was restored from the pre-update backup.
    #[serde(default)]
    pub restored: bool,
    /// The version that runs now has written the audit record of `state`.
    #[serde(default)]
    pub audited: bool,
    /// `None` (`""`) in a file written before it was kept.
    #[serde(default, with = "wyrm_core::named::serde_or_empty")]
    pub role: Option<UpdateRole>,
    /// Seconds the site was without its broker (stop to router up).
    #[serde(default)]
    pub without_s: u64,
}

impl UpdateFile {
    pub fn load(data_dir: &Path) -> Option<Self> {
        let bytes = std::fs::read(data_dir.join(STATE_FILE)).ok()?;
        if bytes.len() > 1 << 20 {
            return None;
        }
        serde_json::from_slice(&bytes).ok()
    }

    /// Written beside the file and renamed over it.
    pub fn save(&self, data_dir: &Path) -> Result<(), LayoutError> {
        let path = data_dir.join(STATE_FILE);
        let bytes = serde_json::to_vec_pretty(self).map_err(LayoutError::Encode)?;
        wyrm_secret::secret::write_private(&path, &bytes).map_err(|e| io(&path, e))?;
        sync_dir(data_dir)?;
        Ok(())
    }

    pub fn in_trial(&self) -> bool {
        self.state == UpdateState::Trial
    }

    /// May the guard start the other version of this update at a next start,
    /// so the version before the one that runs be the next to open the files?
    /// While the update is in its trial (a kill, or a trial given up, is
    /// followed by the way back), from the moment a rollback of a confirmed
    /// update is asked (the guard goes back at the next start, however the
    /// process ends), and after a rollback until the version it left current
    /// came up once (`settled`: until then the guard may switch again). The
    /// audit journal writes in the form every earlier version opens while this
    /// holds, and only then may the guard make the older version current.
    pub fn previous_may_start(&self) -> bool {
        match self.state {
            UpdateState::Trial => true,
            UpdateState::Confirmed => !self.rollback.is_empty(),
            UpdateState::RolledBack | UpdateState::Failed => !self.settled,
        }
    }

    /// The stores whose SCHEMA the update moved.
    pub fn moved(&self) -> Vec<String> {
        moved(&self.from_schemas, &self.to_schemas)
    }

    /// Is the old version of a confirmed update no longer kept? Called at
    /// each start of the broker (`at_start`) and then once an hour with
    /// `past_s`, the seconds this process has seen the clock past
    /// `keep_until` without a break. One reading of the clock decides
    /// nothing (a host without a clock battery starts with a wrong time):
    /// the time must be past `keep_until` at two starts, or for a full hour
    /// of one run. A clock that is before `keep_until` again forgets the
    /// starts counted. Never in a trial. `true`: the old version and the
    /// pre-update backup may go.
    pub fn expire(&mut self, now: u64, at_start: bool, past_s: u64) -> bool {
        match self.state {
            UpdateState::RolledBack => return true,
            UpdateState::Confirmed => {}
            UpdateState::Trial | UpdateState::Failed => return false,
        }
        if now <= self.keep_until {
            self.expired_starts = 0;
            return false;
        }
        if at_start {
            self.expired_starts = self.expired_starts.saturating_add(1);
        }
        self.expired_starts >= 2 || past_s >= 3600
    }
}

/// Note that the guard ran (`data_dir/update.guard`): a broker in
/// `updates.mode: "self"` updates only when the guard ran before it started.
pub fn stamp_guard(data_dir: &Path, version: &str) {
    // the first start of a broker: the guard runs before it made the directory.
    // Without the stamp the broker refuses a self update (fails closed): said here.
    if let Err(e) = std::fs::create_dir_all(data_dir) {
        tracing::error!(dir = %data_dir.display(), "guard: no stamp, self updates stay refused: {e}");
        return;
    }
    let stamp = GuardStamp {
        at: now_s(),
        version: version.to_owned(),
    };
    let path = data_dir.join(GUARD_STAMP);
    let text = serde_json::to_string(&stamp).unwrap_or_default();
    if let Err(e) = wyrm_secret::secret::write_private(&path, text.as_bytes()) {
        tracing::error!(file = %path.display(), "guard: no stamp, self updates stay refused: {e}");
    }
}

/// `data_dir/update.guard`: when the guard ran (unix seconds) and the version it found.
#[derive(serde::Serialize, serde::Deserialize)]
struct GuardStamp {
    at: u64,
    #[serde(default)]
    version: String,
}

/// When the guard ran last (unix seconds).
pub fn guard_stamp(data_dir: &Path) -> Option<u64> {
    let bytes = std::fs::read(data_dir.join(GUARD_STAMP)).ok()?;
    serde_json::from_slice::<GuardStamp>(&bytes)
        .ok()
        .map(|s| s.at)
}

/// What the guard did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Guarded {
    /// No update in its trial, or the trial goes on.
    Nothing,
    /// `current` points at the old version again.
    RolledBack {
        from: String,
        to: String,
        restored: bool,
    },
    /// A rollback was due and could not be done as a whole; the text says
    /// which version is current and on what state.
    Stuck(String),
}

fn other_of<'a>(u: &'a UpdateFile, current: &str) -> &'a str {
    if current == u.from {
        &u.to
    } else {
        &u.from
    }
}

/// `wyrmd update-guard`: run before every start of the broker, by the
/// previous version's binary (`<prefix>/bin/wyrmd-guard`).
///
/// It counts each start of a version in its trial. It takes an update back
/// when the new version gave its trial up (exit code 76 and its reason),
/// when [`MAX_ATTEMPTS`] starts did not end the trial, or when a rollback
/// was asked for on purpose: where the update moved a SCHEMA it restores
/// those stores from the pre-update backup, then points `current` back at
/// the old version. The clock decides nothing: a host that was off for a
/// day comes back into the trial it left.
///
/// **It never leaves the broker without a version to start because a
/// restore failed.** When the stores cannot be restored (the backup is
/// gone or changed, a file cannot be written), the old version is made
/// current on the state as it is and the state is `failed` with the reason.
/// If the version that is current after a rollback then does not come up
/// in [`MAX_ATTEMPTS`] starts, the other version is made current. Errors
/// of writing `update.json` are said and passed over.
///
/// With `keys` (a broker in `updates.mode: "self"`) the version that is
/// current is verified before the guard lets it start
/// ([`Layout::verify`]): a binary that is not the one a signed release
/// names (or one put there by hand) is never started. The other version of
/// the update is made current if it verifies and opens the files as they
/// are (see [`verified_current`]); else the guard returns `Err` and nothing
/// starts. That is the one case in which it blocks a start.
pub fn guard(
    layout: &Layout,
    data_dir: &Path,
    version: &str,
    keys: Option<&[VerifyingKey]>,
) -> Result<Guarded, LayoutError> {
    stamp_guard(data_dir, version);
    let done = match UpdateFile::load(data_dir) {
        Some(u) => decide(layout, data_dir, u),
        None => Guarded::Nothing,
    };
    if let Some(keys) = keys {
        verified_current(layout, data_dir, keys)?;
    }
    Ok(done)
}

fn save_or_say(u: &UpdateFile, data_dir: &Path) {
    if let Err(e) = u.save(data_dir) {
        eprintln!("update-guard: {STATE_FILE} is not written: {e}");
    }
}

pub(super) fn decide(layout: &Layout, data_dir: &Path, mut u: UpdateFile) -> Guarded {
    let now = now_s();
    let current = layout.current_version().unwrap_or_default();
    if u.state == UpdateState::Trial && current == u.from {
        // the old version stopped before `current` moved: nothing ran
        u.state = UpdateState::RolledBack;
        u.reason = format!("the broker stopped before wyrmd {} was made current", u.to);
        u.ended = now;
        u.audited = false;
        u.settled = true;
        save_or_say(&u, data_dir);
        return Guarded::RolledBack {
            from: u.from,
            to: u.to,
            restored: false,
        };
    }
    let why = match u.state {
        UpdateState::Trial if !u.failed.is_empty() => {
            Some(format!("wyrmd {} gave its trial up: {}", u.to, u.failed))
        }
        UpdateState::Trial if u.attempts >= MAX_ATTEMPTS => Some(format!(
            "wyrmd {} was started {} times and did not end its trial",
            u.to, u.attempts
        )),
        UpdateState::Trial => {
            // this start of the new version is let through, and counted
            u.attempts += 1;
            save_or_say(&u, data_dir);
            return Guarded::Nothing;
        }
        UpdateState::Confirmed if !u.rollback.is_empty() => {
            Some(format!("rolled back by {}", u.rollback))
        }
        UpdateState::RolledBack | UpdateState::Failed if !u.settled => {
            // the version a rollback left current must come up once
            if u.starts < MAX_ATTEMPTS {
                u.starts += 1;
                save_or_say(&u, data_dir);
                return Guarded::Nothing;
            }
            let other = other_of(&u, &current).to_owned();
            let said = format!(
                "wyrmd {current} did not come up in {} starts after the rollback",
                u.starts
            );
            u.starts = 0;
            u.audited = false;
            u.state = UpdateState::Failed;
            u.ended = now;
            if check_version(&other).is_ok() && layout.switch(&other).is_ok() {
                u.reason = format!("{}; {said}: wyrmd {other} is current", u.reason);
            } else {
                // nothing else to start: this one goes on being tried
                u.settled = true;
                u.reason = format!("{}; {said}, and wyrmd {other} is gone", u.reason);
            }
            save_or_say(&u, data_dir);
            return Guarded::Stuck(u.reason);
        }
        _ => None,
    };
    let Some(why) = why else {
        return Guarded::Nothing;
    };
    u.ended = now;
    u.audited = false;
    u.rollback.clear();
    u.starts = 0;
    u.settled = false;
    if check_version(&u.from).is_err() || !layout.bin_of(&u.from).is_file() {
        // the old version cannot be started: the new one stays
        u.state = UpdateState::Failed;
        u.reason = format!(
            "{why}; not rolled back: {} is gone; wyrmd {} stays",
            layout.bin_of(&u.from).display(),
            u.to
        );
        u.settled = true;
        save_or_say(&u, data_dir);
        return Guarded::Stuck(u.reason);
    }
    let moved = u.moved();
    let restored = if moved.is_empty() || u.role == Some(UpdateRole::Standby) {
        Ok(false)
    } else {
        restore_for(data_dir, &u, &moved).map(|()| true)
    };
    if let Err(e) = layout.switch(&u.from) {
        u.state = UpdateState::Failed;
        u.reason = format!("{why}; not rolled back: {e}; wyrmd {} stays", u.to);
        u.settled = true;
        save_or_say(&u, data_dir);
        return Guarded::Stuck(u.reason);
    }
    match restored {
        Ok(restored) => {
            u.state = UpdateState::RolledBack;
            u.reason = why;
            u.restored = restored;
            save_or_say(&u, data_dir);
            Guarded::RolledBack {
                from: u.from,
                to: u.to,
                restored,
            }
        }
        Err(e) => {
            // the old version is started all the same, on the state as it is
            u.state = UpdateState::Failed;
            u.restored = false;
            u.reason = format!(
                "{why}; the control plane ({}) was not restored: {e}; wyrmd {} runs on the \
                 state wyrmd {} left",
                moved.join(", "),
                u.from,
                u.to
            );
            save_or_say(&u, data_dir);
            Guarded::Stuck(u.reason)
        }
    }
}

/// The pre-update backup of `u`, checked, and the stores `moved` put back.
fn restore_for(data_dir: &Path, u: &UpdateFile, moved: &[String]) -> Result<(), String> {
    if u.backup.is_empty() || !plain_name(&u.backup, 200) {
        return Err("the update has no pre-update backup".into());
    }
    let backup = data_dir.join("backups").join(&u.backup);
    let (sha, _) = sha256_file(&backup).map_err(|e| format!("the pre-update backup: {e}"))?;
    if sha != u.backup_sha256 {
        return Err(format!(
            "the pre-update backup {} is not the file the update made",
            u.backup
        ));
    }
    restore_control(data_dir, &backup, moved, &u.stores)
        .map_err(|e| format!("pre-update backup {}: {e}", u.backup))
}

/// The version `current` names is verified, or another version of the
/// update that is; `Err` when nothing verified can be started.
///
/// The other version is made current only where it opens the files as they
/// are: the newer one (`to`) always, the older one (`from`) only while
/// [`UpdateFile::previous_may_start`] holds. In any other state (a
/// confirmed update, a rollback that settled) the version that runs wrote
/// what an older one may refuse (a batch announced in the audit anchor).
fn verified_current(
    layout: &Layout,
    data_dir: &Path,
    keys: &[VerifyingKey],
) -> Result<(), LayoutError> {
    let current = layout
        .current_version()
        .ok_or_else(|| LayoutError::CurrentNotVersion(layout.current()))?;
    let Err(why) = layout.verify(&current, keys) else {
        return Ok(());
    };
    let mut u = UpdateFile::load(data_dir);
    let other = u
        .as_ref()
        .filter(|u| current == u.from || u.previous_may_start())
        .map(|u| other_of(u, &current).to_owned())
        .filter(|o| o != &current && layout.verify(o, keys).is_ok());
    let Some(other) = other else {
        return Err(LayoutError::NothingVerified(Box::new(why)));
    };
    layout.switch(&other)?;
    if let Some(u) = u.as_mut() {
        u.state = UpdateState::Failed;
        u.reason = format!("{why}; wyrmd {other} is current");
        u.ended = now_s();
        u.audited = false;
        u.settled = true;
        u.rollback.clear();
        save_or_say(u, data_dir);
    }
    eprintln!("update-guard: {why}; wyrmd {other} is current");
    Ok(())
}
