//! Who has the broker, a package or a link now (ADR 0048 §1.9, ADR 0087 §2).
//!
//! A claim is tried, never waited for: who comes second is told `busy`. The rule of all of them:
//! **enter your claim first, then look at the others**. So of two that exclude each other at least
//! one sees the other one; both may be refused. No two locks of [`Claims`] are held at once.
//!
//! Each claim is an owned guard, given back when it is dropped, whatever way the operation ends.

use super::*;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

/// The claims of one broker. They outlive the rebuilds of its router.
#[derive(Default)]
pub(super) struct Claims {
    /// Packages that one operation works on now, each from its first step to its last (an update
    /// with its health check, a rollback, an install, a removal, a restore that touches a link of
    /// the package). Not persisted: a report left `checking` by a broker that ended is closed at
    /// the next start ([`updates::keep`]).
    packages: Mutex<BTreeMap<String, Phase>>,
    /// Links that a restore replaces or `use_package` moves now.
    links: Mutex<BTreeSet<String>>,
    /// Links whose definition is read, compared and written now, with how many do it.
    edits: Mutex<BTreeMap<String, usize>>,
    /// The ids that become links now.
    new_links: Mutex<BTreeSet<String>>,
    /// The links whose private data the running backup copies.
    copying: Mutex<BTreeSet<String>>,
    /// The broker is taken for a restore with `mode: replace` or its own update.
    broker: AtomicBool,
    /// Long steps in flight (package installs): a rebuild of the router waits for them instead of
    /// stopping them halfway.
    steps: AtomicUsize,
    /// Set while the broker stops for a rebuild: a new long step answers `busy` instead of
    /// starting on a broker that is going away.
    closing: AtomicBool,
}

/// What holds a package.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    /// An operation changes it: an install, the first steps of an update, a
    /// rollback, a removal, a restore of one of its links.
    Working,
    /// Its update is being checked (ADR 0048 §1.5); `stop`: who asked to
    /// stop the check and roll back.
    Checking { stop: Option<String> },
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

fn busy(message: impl Into<String>) -> LinkError {
    LinkError::new(Status::Busy, message.into())
}

/// The `busy` of a package that an operation holds.
fn busy_package(name: &str, phase: &Phase) -> LinkError {
    busy(match phase {
        Phase::Checking { .. } => format!(
            "the update of {name} is being checked (sys/packages/{name}/last_update); \
             try again when it ends, or stop it with rollback"
        ),
        Phase::Working => format!(
            "{name} is being installed, updated, rolled back or restored; try again \
             when it ends"
        ),
    })
}

/// One operation on a package, from its first step to its last: while it lives no other update,
/// rollback, install, removal or restore of that package starts.
pub(super) struct PackageClaim {
    claims: Arc<Claims>,
    name: String,
}

impl PackageClaim {
    /// The health check starts: `rollback` may now ask it to stop.
    pub fn checking(&self) {
        if let Some(p) = lock(&self.claims.packages).get_mut(&self.name) {
            *p = Phase::Checking { stop: None };
        }
    }
}

impl Drop for PackageClaim {
    fn drop(&mut self) {
        lock(&self.claims.packages).remove(&self.name);
    }
}

/// One restore that replaces a link (`install_backup`, the broker restore), or its move to another
/// package (`use_package`): nothing else stops, starts, backs up or replaces the link meanwhile.
pub(super) struct LinkClaim {
    claims: Arc<Claims>,
    id: String,
}

impl Drop for LinkClaim {
    fn drop(&mut self) {
        lock(&self.claims.links).remove(&self.id);
    }
}

/// A short change of a link's definition: what is read under it is what is written over. No
/// operation takes the link or its package meanwhile, so none of them goes on with the definition
/// from before the change. Taken after every wait of the action, given back before a restart. Two
/// edits do not refuse each other: the registry has them one after the other.
pub(super) struct Edit {
    claims: Arc<Claims>,
    id: String,
}

impl Drop for Edit {
    fn drop(&mut self) {
        let mut edits = lock(&self.claims.edits);
        match edits.get_mut(&self.id) {
            Some(n) if *n > 1 => *n -= 1,
            Some(_) | None => {
                edits.remove(&self.id);
            }
        }
    }
}

/// An id that becomes a link: until it is dropped nobody else makes a link of it, so the
/// files in `links/<id>` and the registry are of one install.
pub(super) struct NewLink {
    claims: Arc<Claims>,
    id: String,
}

impl NewLink {
    pub fn id(&self) -> &str {
        &self.id
    }
}

impl Drop for NewLink {
    fn drop(&mut self) {
        lock(&self.claims.new_links).remove(&self.id);
    }
}

/// The broker, for a restore with `mode: replace` or its own update: no package or link is taken
/// meanwhile.
pub(super) struct BrokerClaim {
    claims: Arc<Claims>,
    kept: bool,
}

impl BrokerClaim {
    /// Nobody gets the broker back: it stops, and the next start applies what is staged.
    pub fn keep(mut self) {
        self.kept = true;
    }
}

impl Drop for BrokerClaim {
    fn drop(&mut self) {
        if !self.kept {
            self.claims.broker.store(false, SeqCst);
        }
    }
}

/// The links whose private data the one running backup copies: no update, rollback or restore
/// changes such a link meanwhile.
pub(super) struct Copying {
    claims: Arc<Claims>,
}

impl Drop for Copying {
    fn drop(&mut self) {
        lock(&self.claims.copying).clear();
    }
}

/// One long step in flight, of an action or of a task that outlives it.
pub(super) struct LongStep {
    claims: Arc<Claims>,
}

impl Drop for LongStep {
    fn drop(&mut self) {
        self.claims.steps.fetch_sub(1, SeqCst);
    }
}

impl Claims {
    /// Take package `name`; `busy` while another operation has it, while the broker is taken, or
    /// while a backup copies the data of one of its `links`, an [`Edit`] changes one, or an
    /// operation has another package that one runs. `links` are with the packages that each runs,
    /// and read after the claim: a backup, a restore or an edit that starts now sees it. The
    /// packages in `mine` are those of the caller itself.
    pub fn package(
        self: &Arc<Self>,
        name: &str,
        mine: &BTreeSet<String>,
        links: impl FnOnce() -> Vec<(String, BTreeSet<String>)>,
    ) -> Result<PackageClaim, LinkError> {
        {
            let mut held = lock(&self.packages);
            if let Some(phase) = held.get(name) {
                return Err(busy_package(name, phase));
            }
            held.insert(name.to_owned(), Phase::Working);
        }
        let claim = PackageClaim {
            claims: self.clone(),
            name: name.to_owned(),
        };
        let (links, runs): (Vec<_>, Vec<_>) = links().into_iter().unzip();
        let theirs = |p: &&String| *p != name && !mine.contains(*p);
        let other = || {
            let mut all = runs.iter().flatten().filter(theirs);
            all.find_map(|p| self.package_busy(p))
        };
        let others = || self.copied(&links).or_else(|| self.edited(&links));
        match self.broker_taken().or_else(others).or_else(other) {
            Some(e) => Err(e),
            None => Ok(claim),
        }
    }

    /// Take link `id`; `busy` while another operation has it, while the broker is taken, or while
    /// a backup copies its data or an [`Edit`] changes it.
    pub fn link(self: &Arc<Self>, id: &str) -> Result<LinkClaim, LinkError> {
        if !lock(&self.links).insert(id.to_owned()) {
            return Err(link_held(id));
        }
        let claim = LinkClaim {
            claims: self.clone(),
            id: id.to_owned(),
        };
        let me = [id.to_owned()];
        let others = || self.copied(&me).or_else(|| self.edited(&me));
        match self.broker_taken().or_else(others) {
            Some(e) => Err(e),
            None => Ok(claim),
        }
    }

    /// Change the definition of link `id`; `busy` while an operation holds it or a package of it,
    /// which `packages_of` names.
    pub fn edit(
        self: &Arc<Self>,
        id: &str,
        packages_of: impl Fn(&str) -> BTreeSet<String>,
    ) -> Result<Edit, LinkError> {
        self.edit_unless(id, packages_of, Self::package_busy)
    }

    /// [`Self::edit`] that the health check of an update lets through: for a change that gives no
    /// right and restarts nothing.
    pub fn edit_in_check(
        self: &Arc<Self>,
        id: &str,
        packages_of: impl Fn(&str) -> BTreeSet<String>,
    ) -> Result<Edit, LinkError> {
        self.edit_unless(id, packages_of, Self::package_working)
    }

    fn edit_unless(
        self: &Arc<Self>,
        id: &str,
        packages_of: impl Fn(&str) -> BTreeSet<String>,
        held: impl Fn(&Self, &str) -> Option<LinkError>,
    ) -> Result<Edit, LinkError> {
        *lock(&self.edits).entry(id.to_owned()).or_default() += 1;
        let edit = Edit {
            claims: self.clone(),
            id: id.to_owned(),
        };
        let package = || packages_of(id).iter().find_map(|name| held(self, name));
        match self.link_busy(id).or_else(package) {
            Some(e) => Err(e),
            None => Ok(edit),
        }
    }

    /// Take `id` before it is looked up and before a file of it is written; `busy` while
    /// another install has it. A restore takes it too, inside its [`LinkClaim`].
    pub fn new_link(self: &Arc<Self>, id: &str) -> Result<NewLink, LinkError> {
        if !lock(&self.new_links).insert(id.to_owned()) {
            return Err(busy(format!(
                "link {id} is being installed; try again when it ends"
            )));
        }
        Ok(NewLink {
            claims: self.clone(),
            id: id.to_owned(),
        })
    }

    /// Take the broker; `busy` while an operation holds a package or a link, or another one has
    /// the broker.
    pub fn broker(self: &Arc<Self>) -> Result<BrokerClaim, LinkError> {
        if self.broker.swap(true, SeqCst) {
            return Err(busy("a restore is being staged; one at a time"));
        }
        let claim = BrokerClaim {
            claims: self.clone(),
            kept: false,
        };
        match self.holder() {
            Some(_) => Err(busy(
                "a package or a link is being installed, updated, rolled back or restored; \
                 try again when it ends",
            )),
            None => Ok(claim),
        }
    }

    /// Show the `links` whose data the one running backup copies; `busy` while an operation holds
    /// one of them or a package of it, which `packages_of` names.
    pub fn copying(
        self: &Arc<Self>,
        links: BTreeSet<String>,
        packages_of: impl Fn(&str) -> BTreeSet<String>,
    ) -> Result<Copying, LinkError> {
        lock(&self.copying).clone_from(&links);
        let claim = Copying {
            claims: self.clone(),
        };
        let held = |id: &String| {
            let package = || self.any_package_busy(&packages_of(id));
            self.link_busy(id).or_else(package)
        };
        match links.iter().find_map(held) {
            Some(e) => Err(e),
            None => Ok(claim),
        }
    }

    /// Count a long step; `busy` while the broker closes for a rebuild (the caller tries again on
    /// the new one). Counted first, then looked: either [`Claims::quiesce`] sees this step and
    /// waits for it, or the step sees the flag and backs off.
    pub fn long_step(self: &Arc<Self>) -> Result<LongStep, LinkError> {
        self.steps.fetch_add(1, SeqCst);
        let step = LongStep {
            claims: self.clone(),
        };
        match self.closing() {
            true => Err(busy("the broker is restarting; try again")),
            false => Ok(step),
        }
    }

    /// Before the broker stops for a rebuild: refuse new long steps and wait (at most `max`) for
    /// those in flight, so an install finishes on the broker that started it.
    pub async fn quiesce(&self, max: Duration) {
        self.closing.store(true, SeqCst);
        let until = tokio::time::Instant::now() + max;
        while self.steps.load(SeqCst) > 0 && tokio::time::Instant::now() < until {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }

    /// The new broker is up: long steps run again.
    pub fn reopen(&self) {
        self.closing.store(false, SeqCst);
    }

    /// Does the broker close for a rebuild?
    pub fn closing(&self) -> bool {
        self.closing.load(SeqCst)
    }

    #[cfg(test)]
    pub fn steps(&self) -> usize {
        self.steps.load(SeqCst)
    }

    /// Has a restore or an update the broker?
    pub fn has_broker(&self) -> bool {
        self.broker.load(SeqCst)
    }

    /// The `busy` of an operation while the broker is taken.
    fn broker_taken(&self) -> Option<LinkError> {
        self.has_broker().then(|| {
            busy("a restore is replacing this broker's state; try again after its restart")
        })
    }

    /// The package or link that an operation holds now, in words.
    pub fn holder(&self) -> Option<String> {
        if let Some(name) = lock(&self.packages).keys().next() {
            return Some(format!(
                "package {name} is being installed, updated or rolled back"
            ));
        }
        let links = lock(&self.links);
        let id = links.iter().next()?;
        Some(format!("link {id} is being restored"))
    }

    /// The `busy` of link `id` while an operation holds it.
    pub fn link_busy(&self, id: &str) -> Option<LinkError> {
        lock(&self.links).contains(id).then(|| link_held(id))
    }

    /// The `busy` of package `name` while an operation holds it.
    pub fn package_busy(&self, name: &str) -> Option<LinkError> {
        let held = lock(&self.packages);
        held.get(name).map(|phase| busy_package(name, phase))
    }

    /// The `busy` of package `name` while an operation changes it: not in its health check.
    fn package_working(&self, name: &str) -> Option<LinkError> {
        let held = lock(&self.packages);
        let phase = held.get(name).filter(|p| **p == Phase::Working)?;
        Some(busy_package(name, phase))
    }

    /// [`Self::package_busy`] of the first of `names` that an operation holds.
    fn any_package_busy(&self, names: &BTreeSet<String>) -> Option<LinkError> {
        names.iter().find_map(|name| self.package_busy(name))
    }

    /// The `busy` of an operation that would change one of `links` while
    /// the running backup copies its private data.
    pub fn copied(&self, links: &[String]) -> Option<LinkError> {
        let copying = lock(&self.copying);
        let l = links.iter().find(|l| copying.contains(*l))?;
        Some(busy(format!(
            "a backup is copying the data of link {l}; try again when it is made"
        )))
    }

    /// The `busy` of an operation on one of `links` while an [`Edit`] changes it.
    fn edited(&self, links: &[String]) -> Option<LinkError> {
        let edits = lock(&self.edits);
        let l = links.iter().find(|l| edits.contains_key(*l))?;
        Some(busy(format!("link {l} is being changed; try again")))
    }

    #[cfg(test)]
    pub fn is_edited(&self, id: &str) -> bool {
        lock(&self.edits).contains_key(id)
    }

    /// Who asked to stop the check of package `name` and roll back.
    pub fn stop_requested(&self, name: &str) -> Option<String> {
        match lock(&self.packages).get(name) {
            Some(Phase::Checking { stop }) => stop.clone(),
            Some(Phase::Working) | None => None,
        }
    }

    /// Ask the running check of package `name` to roll back now; `false`: none runs.
    pub fn request_stop(&self, name: &str, sub: &str) -> bool {
        match lock(&self.packages).get_mut(name) {
            Some(Phase::Checking { stop }) => {
                *stop = Some(sub.to_owned());
                true
            }
            Some(Phase::Working) | None => false,
        }
    }
}

fn link_held(id: &str) -> LinkError {
    busy(format!(
        "link {id} is being restored or moved to another package; try again when it ends"
    ))
}

/// What an action read of link `id` is not what the link is.
pub(super) fn changed_meanwhile(id: &str) -> LinkError {
    busy(format!("link {id} was changed meanwhile; try again"))
}

/// The packages whose code link `id` runs.
fn packages_of(ctl: &Control, id: &str) -> BTreeSet<String> {
    let reg = ctl.snapshot();
    let packages = reg.links.get(id).map(params_reach::packages_of);
    packages.unwrap_or_default()
}

impl Control {
    /// [`Claims::package`], with the links that run it.
    pub(super) fn claim_package(&self, name: &str) -> Result<PackageClaim, LinkError> {
        self.claim_one_of(name, &BTreeSet::new())
    }

    /// [`Claims::package`] of each of `names`, for one operation on all of them.
    pub(super) fn claim_packages(
        &self,
        names: &BTreeSet<String>,
    ) -> Result<Vec<PackageClaim>, LinkError> {
        let claims = names.iter().map(|name| self.claim_one_of(name, names));
        claims.collect()
    }

    fn claim_one_of(&self, name: &str, mine: &BTreeSet<String>) -> Result<PackageClaim, LinkError> {
        self.claims.package(name, mine, || {
            let links = updates::links_of(self, name).into_iter();
            let with = |l: LinkDef| (l.id.clone(), params_reach::packages_of(&l));
            links.map(with).collect()
        })
    }

    /// [`Claims::link`].
    pub(super) fn claim_link(&self, id: &str) -> Result<LinkClaim, LinkError> {
        self.claims.link(id)
    }

    /// [`Claims::edit`].
    pub(super) fn claim_edit(&self, id: &str) -> Result<Edit, LinkError> {
        self.claims.edit(id, |id| packages_of(self, id))
    }

    /// [`Claims::edit_in_check`].
    pub(super) fn claim_edit_in_check(&self, id: &str) -> Result<Edit, LinkError> {
        self.claims.edit_in_check(id, |id| packages_of(self, id))
    }

    /// [`Claims::edit`] of a link that was read as `def`; `busy` too when it is another one now.
    pub(super) fn edit_of(&self, def: &LinkDef) -> Result<Edit, LinkError> {
        let edit = self.claim_edit(&def.id)?;
        match self.snapshot().links.get(&def.id) == Some(def) {
            true => Ok(edit),
            false => Err(changed_meanwhile(&def.id)),
        }
    }

    /// [`Claims::new_link`].
    pub(super) fn new_link(&self, id: &str) -> Result<NewLink, LinkError> {
        self.claims.new_link(id)
    }

    /// [`Claims::copying`].
    pub(super) fn claim_copying(&self, links: BTreeSet<String>) -> Result<Copying, LinkError> {
        self.claims.copying(links, |id| packages_of(self, id))
    }

    /// [`Claims::long_step`].
    pub(super) fn busy(&self) -> Result<LongStep, LinkError> {
        self.claims.long_step()
    }

    /// [`Claims::quiesce`].
    pub async fn quiesce(&self, max: Duration) {
        self.claims.quiesce(max).await;
    }

    /// [`Claims::reopen`].
    pub fn reopen(&self) {
        self.claims.reopen();
    }

    /// Is the broker taken for a restore with `mode: replace` or its own update?
    pub fn is_replacing(&self) -> bool {
        self.claims.has_broker()
    }

    /// Is package `name` held by an operation now, the health check of its update too
    /// (ADR 0048 §1.5)?
    pub fn package_updating(&self, name: &str) -> bool {
        self.claims.package_busy(name).is_some()
    }

    /// `busy` while an operation holds package `name`.
    pub(super) fn not_updating(&self, name: &str) -> Result<(), LinkError> {
        self.claims.package_busy(name).map_or(Ok(()), Err)
    }

    /// The `busy` of a link that an operation holds: a restore of it, or
    /// any operation on its package.
    pub(super) fn link_busy(&self, id: &str) -> Option<LinkError> {
        let updating = || self.link_updating(id);
        self.claims.link_busy(id).or_else(updating)
    }

    /// The `busy` of a link whose package an operation holds.
    pub(super) fn link_updating(&self, id: &str) -> Option<LinkError> {
        self.claims.any_package_busy(&packages_of(self, id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Barrier;

    const ROUNDS: usize = 2_000;

    /// Two operations that exclude each other, started at the same moment again and again: never
    /// do both go on. `a` and `b` say whether theirs did; it is held until both have said.
    fn one_at_a_time<A, B>(
        a: impl Fn(&Arc<Claims>) -> Result<A, LinkError> + Sync,
        b: impl Fn(&Arc<Claims>) -> Result<B, LinkError> + Sync,
    ) {
        let claims = Arc::new(Claims::default());
        let (start, said) = (Barrier::new(2), Barrier::new(2));
        let (both, bad) = (AtomicUsize::new(0), AtomicUsize::new(0));
        fn side<T>(
            [start, said]: [&Barrier; 2],
            [both, bad]: [&AtomicUsize; 2],
            first: bool,
            take: impl Fn() -> Result<T, LinkError>,
        ) {
            for round in 0..ROUNDS {
                start.wait();
                let got = take();
                if got.is_ok() {
                    both.fetch_add(1, SeqCst);
                }
                said.wait();
                if first && both.load(SeqCst) == 2 {
                    bad.store(round + 1, SeqCst);
                }
                said.wait();
                drop(got);
                if first {
                    both.store(0, SeqCst);
                }
                said.wait();
            }
        }
        std::thread::scope(|s| {
            s.spawn(|| side([&start, &said], [&both, &bad], true, || a(&claims)));
            s.spawn(|| side([&start, &said], [&both, &bad], false, || b(&claims)));
        });
        assert_eq!(bad.into_inner(), 0, "both went on in that round");
        assert!(a(&claims).is_ok(), "nothing is left of a refused claim");
        assert!(b(&claims).is_ok(), "nothing is left of a refused claim");
    }

    fn package(c: &Arc<Claims>) -> Result<PackageClaim, LinkError> {
        c.package("p", &BTreeSet::new(), || {
            vec![("l".to_owned(), BTreeSet::from(["p".to_owned()]))]
        })
    }

    fn copying(c: &Arc<Claims>) -> Result<Copying, LinkError> {
        c.copying(BTreeSet::from(["l".to_owned()]), |_| {
            BTreeSet::from(["p".to_owned()])
        })
    }

    #[test]
    fn a_package_and_a_backup_of_its_link() {
        one_at_a_time(package, copying);
    }

    fn edit(c: &Arc<Claims>) -> Result<Edit, LinkError> {
        c.edit("l", |_| BTreeSet::from(["p".to_owned()]))
    }

    #[test]
    fn an_edit_and_the_package() {
        one_at_a_time(edit, package);
    }

    #[test]
    fn an_edit_and_an_operation_on_the_link() {
        one_at_a_time(edit, |c| c.link("l"));
    }

    #[test]
    fn edits_of_one_link_do_not_refuse_each_other() {
        let claims = Arc::new(Claims::default());
        let (one, two) = (edit(&claims).unwrap(), edit(&claims).unwrap());
        drop(one);
        assert_eq!(package(&claims).err().unwrap().status, Status::Busy);
        drop(two);
        assert!(package(&claims).is_ok() && claims.link("l").is_ok());
        // one that is refused leaves nothing
        let held = package(&claims).unwrap();
        assert_eq!(edit(&claims).err().unwrap().status, Status::Busy);
        drop(held);
        assert!(package(&claims).is_ok());
    }

    #[test]
    fn a_link_and_its_backup() {
        one_at_a_time(|c| c.link("l"), copying);
    }

    #[test]
    fn a_package_and_the_broker() {
        one_at_a_time(package, |c| c.broker());
    }

    #[test]
    fn a_link_and_the_broker() {
        one_at_a_time(|c| c.link("l"), |c| c.broker());
    }

    /// A rebuild waits for the long steps that began before it, and no new one begins.
    #[tokio::test(start_paused = true)]
    async fn no_long_step_begins_while_the_broker_closes() {
        let claims = Arc::new(Claims::default());
        let step = claims.long_step().unwrap();
        let max = Duration::from_secs(60);
        let closes = tokio::spawn({
            let claims = claims.clone();
            async move { claims.quiesce(max).await }
        });
        tokio::time::sleep(Duration::from_secs(1)).await;
        assert!(claims.closing() && !closes.is_finished());
        assert_eq!(claims.long_step().err().unwrap().status, Status::Busy);
        assert_eq!(claims.steps(), 1, "a refused one is not counted");
        drop(step);
        closes.await.unwrap();
        claims.reopen();
        assert!(claims.long_step().is_ok());
    }

    #[test]
    fn a_kept_broker_is_not_given_back() {
        let claims = Arc::new(Claims::default());
        drop(claims.broker().unwrap());
        assert!(!claims.has_broker());
        claims.broker().unwrap().keep();
        assert!(claims.has_broker() && package(&claims).is_err());
    }
}
