//! The official links manifest in the broker (ADR 0043): the copy of
//! `links/official.json` this build was made with, `packages.repository:
//! "official"`, and the catalogue of `sys/links` (`attr.catalog`): one row
//! per built-in driver and per repository package this host can install,
//! with its title, summary, category, version and form.

use crate::def::{PackageDef, PackageKind};
use crate::packages::{platform, RepoEntry};
use std::collections::BTreeMap;
use wyrm_core::named::OrUnknown;
use wyrm_core::Value;
use wyrm_link_sdk::official::{self, Category, Direction, Official};
use wyrm_link_sdk::package::{HostGrants, PackageForm};

/// `links/official.json` as this broker was built.
pub const EMBEDDED: &str = include_str!("../../../links/official.json");

/// The manifest this broker was built with.
#[allow(
    clippy::expect_used,
    reason = "build-time data (`include_str!` of links/official.json): the unit test \
              `the_embedded_manifest_is_valid` calls this very function, so a file that \
              does not parse fails CI before it ships"
)]
pub fn embedded() -> &'static Official {
    static CELL: std::sync::OnceLock<Official> = std::sync::OnceLock::new();
    CELL.get_or_init(|| {
        official::parse(EMBEDDED.as_bytes()).expect("links/official.json is checked by a test")
    })
}

/// `packages.repository` as fetched: `official` is the official index of
/// the manifest this broker was built with; anything else as it is.
pub fn repository_url(configured: Option<&str>) -> Option<String> {
    match configured.map(str::trim) {
        None | Some("") => None,
        Some(official::KEYWORD) => Some(embedded().index_url()),
        Some(url) => Some(url.to_owned()),
    }
}

/// `url` (already resolved) is the official index of the embedded manifest.
pub fn is_official_index(url: Option<&str>) -> bool {
    url == Some(embedded().index_url().as_str())
}

/// What the process form of the official link with built-in driver `driver` needs of the host
/// (ADR 0085).
pub fn host_of_driver(driver: &str) -> HostGrants {
    embedded()
        .by_driver(driver)
        .map(|l| l.host.clone())
        .unwrap_or_default()
}

/// The same for the official process package `name`.
pub fn host_of_package(name: &str) -> HostGrants {
    match embedded().by_package(name) {
        Some((l, PackageForm::Process)) => l.host.clone(),
        Some((_, PackageForm::Wasm)) | None => HostGrants::default(),
    }
}

/// What package `p` asks of the host. One that names nothing and has an official name asks
/// what the official link of that name needs: those released before ADR 0085 do.
pub fn host_asked(p: &PackageDef) -> HostGrants {
    match (p.kind, &p.host) {
        (PackageKind::Wasm, _) => HostGrants::default(),
        (PackageKind::Process, Some(h)) => h.clone(),
        (PackageKind::Process, None) => host_of_package(&p.name),
    }
}

/// What a link of `p` gets of that with no person to ask: what this broker's list names, and
/// nothing for a package that did not come from the project.
pub fn host_unasked(p: &PackageDef) -> HostGrants {
    match (p.kind, p.official) {
        (PackageKind::Process, true) => host_of_package(&p.name),
        (PackageKind::Process, false) | (PackageKind::Wasm, _) => HostGrants::default(),
    }
}

fn row(fields: [(&str, Value); 10]) -> Value {
    Value::Map(
        fields
            .into_iter()
            .map(|(k, v)| (k.to_owned(), v))
            .collect::<BTreeMap<_, _>>(),
    )
}

fn s(v: &str) -> Value {
    Value::Str(v.to_owned())
}

/// The catalogue of `sys/links`: the `drivers` this broker hosts (version =
/// the broker's), then the repository packages built for this host (version
/// = the index's). Each row: `id` (`driver:<code>` or `package:<code>`),
/// `code` (the name `install` / `install_repo` takes), `link` (official link
/// id, empty when none), `title`, `summary`, `category`, `direction` (of the
/// category, ADR 0056: `in`, `out`, `both`, `site`; `in` for none or one this build
/// does not know), `version`, `form` (`builtin`, `wasm`, `process`) and `official`.
///
/// A driver is official when the embedded manifest names it (it is compiled
/// into this binary). A package is official only when `official_repo` (the
/// configured repository is the official index URL) and the embedded
/// manifest lists that package name with the same version and form. A
/// package's `title`, `summary`, `category` and `link` always come from its
/// own index entry, never from the manifest: a repository cannot borrow an
/// official name's description. The manifest holds no hashes; the SHA-256
/// of the index entry is checked at install (ADR 0021).
pub fn catalog(
    drivers: &[&str],
    repo: &[RepoEntry],
    official_repo: bool,
    broker_version: &str,
) -> Value {
    let o = embedded();
    let mut rows = Vec::new();
    for d in drivers {
        let l = o.by_driver(d);
        rows.push(row([
            ("id", s(&format!("driver:{d}"))),
            ("code", s(d)),
            ("link", s(l.map_or("", |l| &l.id))),
            ("title", s(l.map_or(d, |l| &l.title))),
            ("summary", s(l.map_or("", |l| &l.summary))),
            ("category", s(l.map_or("", |l| l.category.name()))),
            (
                "direction",
                s(l.map_or(Direction::In, |l| l.category.direction()).name()),
            ),
            ("version", s(broker_version)),
            ("form", s("builtin")),
            ("official", Value::Bool(l.is_some())),
        ]));
    }
    let host = platform();
    for e in repo.iter().filter(|e| e.asset(&host).is_some()) {
        // what the zip is, from the index alone: a process package has a
        // file per host, one for every host is wasm
        let form = if e.assets.is_empty() {
            PackageForm::Wasm
        } else {
            PackageForm::Process
        };
        let official = official_repo
            && e.kind.as_ref().is_none_or(|k| k.known() == Some(form))
            && o.by_package(&e.name)
                .is_some_and(|(l, f)| f == form && l.version == e.version);
        let title = if e.title.is_empty() {
            &e.name
        } else {
            &e.title
        };
        rows.push(row([
            ("id", s(&format!("package:{}", e.name))),
            ("code", s(&e.name)),
            ("link", s(&e.link)),
            ("title", s(title)),
            ("summary", s(&e.description)),
            ("category", s(e.category.as_ref().map_or("", |c| c.name()))),
            ("direction", s(Direction::of(e.category.as_ref()).name())),
            ("version", s(&e.version)),
            ("form", s(form.name())),
            ("official", Value::Bool(official)),
        ]));
    }
    Value::Array(rows)
}

/// The category of a link on `driver` (`<driver>` or `pkg:<name>`): a built-in
/// driver's from the embedded manifest; a package's from its repository index entry,
/// else from the manifest when it names that package (an official package installed
/// from a zip). `None`: nothing names it (its direction is `in`, ADR 0056).
pub fn category_of(driver: &str, repo: &[RepoEntry]) -> Option<OrUnknown<Category>> {
    let o = embedded();
    match driver.strip_prefix("pkg:") {
        Some(name) => repo
            .iter()
            .find(|e| e.name == name)
            .and_then(|e| e.category.clone())
            .or_else(|| o.by_package(name).map(|(l, _)| l.category.into())),
        None => o.by_driver(driver).map(|l| l.category.into()),
    }
}

/// The direction of a link on `driver` ([`category_of`]; `in` when nothing names it).
pub fn direction_of(driver: &str, repo: &[RepoEntry]) -> Direction {
    Direction::of(category_of(driver, repo).as_ref())
}

/// One way data leaves the site, for `attr.outputs` on `sys/upstream`.
pub struct Output<'a> {
    /// The link id (`downstream/<link>`).
    pub link: &'a str,
    /// Its driver (`pkg:<name>` for a package).
    pub driver: &'a str,
}

/// `attr.outputs` of `sys/upstream` (ADR 0056): one row per link whose category's
/// direction is `out` or `both`, in the order given: `link`, `driver`, `builtin`,
/// `title`, `category`, `direction`. The state of a link is read from its own
/// `sys/links/<id>`. `builtin` is always false since ADR 0074 (no output is built into the
/// broker outside `sys/links`); the field stays for the readers of ADR 0056.
pub fn outputs(links: &[Output<'_>], repo: &[RepoEntry]) -> Value {
    let o = embedded();
    let rows = links
        .iter()
        .filter_map(|l| {
            let title = match l.driver.strip_prefix("pkg:") {
                Some(name) => repo
                    .iter()
                    .find(|e| e.name == name && !e.title.is_empty())
                    .map(|e| e.title.clone())
                    .or_else(|| o.by_package(name).map(|(m, _)| m.title.clone())),
                None => o.by_driver(l.driver).map(|m| m.title.clone()),
            };
            let category = category_of(l.driver, repo);
            let title = title.unwrap_or_else(|| l.link.to_owned());
            let direction = Direction::of(category.as_ref());
            direction.is_output().then(|| {
                Value::Map(BTreeMap::from([
                    ("link".to_owned(), s(l.link)),
                    ("driver".to_owned(), s(l.driver)),
                    ("builtin".to_owned(), Value::Bool(false)),
                    ("title".to_owned(), Value::Str(title)),
                    (
                        "category".to_owned(),
                        s(category.as_ref().map_or("", OrUnknown::name)),
                    ),
                    ("direction".to_owned(), s(direction.name())),
                ]))
            })
        })
        .collect();
    Value::Array(rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_are_the_links_whose_data_leaves_the_site() {
        let host = platform();
        let repo = vec![
            RepoEntry {
                category: Some(OrUnknown::of("History sync")),
                ..process("tsdb", "1.0.0", &host, "Time series")
            },
            RepoEntry {
                category: Some(OrUnknown::of("Robots")),
                ..process("robot", "1.0.0", &host, "Robot")
            },
        ];
        let out = |link: &'static str, driver: &'static str| Output { link, driver };
        let v = outputs(
            &[
                out("plc", "modbus"),
                out("hist", "pkg:tsdb"),
                out("bot", "pkg:robot"),
                out("files", "pkg:s3"),
                out("uns", "uplink-mqtt"),
                out("ha", "pkg:uplink-homeassistant"),
                out("own", "pkg:unknown-zip"),
            ],
            &repo,
        );
        let Value::Array(rows) = v else { panic!() };
        let links: Vec<_> = rows.iter().map(|r| field(r, "link")).collect();
        assert_eq!(links, ["hist", "files", "uns", "ha"]);
        assert_eq!(field(&rows[0], "title"), "Time series");
        assert_eq!(field(&rows[0], "direction"), "out");
        // an official package from a zip: the manifest names its category
        assert_eq!(field(&rows[1], "category"), "File stores");
        assert_eq!(field(&rows[1], "direction"), "both");
        assert_eq!(field(&rows[2], "category"), "Platforms");
        assert_eq!(field(&rows[2], "title"), "MQTT (UNS)");
        // no output is built into the broker outside `sys/links` (ADR 0074)
        for r in &rows {
            let Value::Map(m) = r else { panic!() };
            assert_eq!(m.get("builtin"), Some(&Value::Bool(false)));
        }
    }

    #[test]
    fn the_embedded_manifest_is_valid() {
        let o = embedded();
        assert!(!o.links.is_empty());
        // A broker up to 0.4.3 refuses a package that names `host`, so one that does needs a
        // newer broker. This build may still call itself 0.4.3, and no link may ask for a
        // version that does not exist: the change of the version changes these too.
        let newer = official::version_at_least(env!("CARGO_PKG_VERSION"), "0.4.4");
        for l in &o.links {
            assert!(
                !newer || l.host.is_empty() || official::version_at_least(&l.min_broker, "0.4.4"),
                "{}: min_broker {}: 0.4.3 refuses its `host`; raise it to the first version \
                 after that",
                l.id,
                l.min_broker
            );
            assert_eq!(l.wyrm_link, wyrm_link_sdk::LINK_PROTOCOL, "{}", l.id);
            assert!(
                official::version_at_least(env!("CARGO_PKG_VERSION"), &l.min_broker),
                "{}: min_broker {} is newer than this broker",
                l.id,
                l.min_broker
            );
        }
    }

    #[test]
    fn official_keyword_and_plain_urls() {
        assert_eq!(repository_url(None), None);
        assert_eq!(repository_url(Some(" ")), None);
        let url = repository_url(Some("official")).unwrap();
        assert_eq!(
            url,
            "https://github.com/gencto/wyrm/releases/download/links-index/links-index.json"
        );
        assert_eq!(
            repository_url(Some("https://mirror.plant/links/index.json")).as_deref(),
            Some("https://mirror.plant/links/index.json")
        );
    }

    fn field<'a>(row: &'a Value, k: &str) -> &'a str {
        let Value::Map(m) = row else { panic!("a row") };
        match m.get(k) {
            Some(Value::Str(v)) => v,
            other => panic!("{k}: {other:?}"),
        }
    }

    fn wasm(name: &str, version: &str, title: &str) -> RepoEntry {
        RepoEntry {
            name: name.into(),
            version: version.into(),
            url: Some(format!("{name}.zip")),
            sha256: Some("a".repeat(64)),
            title: title.into(),
            ..RepoEntry::default()
        }
    }

    fn process(name: &str, version: &str, host: &str, title: &str) -> RepoEntry {
        RepoEntry {
            name: name.into(),
            version: version.into(),
            assets: [(
                host.to_owned(),
                wyrm_link_sdk::package::Asset {
                    url: format!("{name}.zip"),
                    sha256: "a".repeat(64),
                },
            )]
            .into(),
            title: title.into(),
            ..RepoEntry::default()
        }
    }

    fn rows(drivers: &[&str], repo: &[RepoEntry], official_repo: bool) -> Vec<Value> {
        match catalog(drivers, repo, official_repo, "0.1.0") {
            Value::Array(rows) => rows,
            v => panic!("an array: {v:?}"),
        }
    }

    fn official(row: &Value) -> bool {
        let Value::Map(m) = row else { panic!("a row") };
        m.get("official") == Some(&Value::Bool(true))
    }

    fn version_of(id: &str) -> String {
        embedded()
            .links
            .iter()
            .find(|l| l.id == id)
            .unwrap()
            .version
            .clone()
    }

    #[test]
    fn catalog_rows_carry_title_and_version() {
        let host = platform();
        let v = version_of("alarm");
        let repo = vec![
            RepoEntry {
                category: Some(wyrm_core::named::OrUnknown::of("Apps")),
                kind: Some(PackageForm::Wasm.into()),
                link: "alarm".into(),
                ..wasm("alarm", &v, "Alarms")
            },
            // not the manifest's version: a package, not an official one
            process("alarm-process", "9.0.0", &host, ""),
            // a category this build does not know: shown as written, direction `in`
            RepoEntry {
                category: Some(wyrm_core::named::OrUnknown::of("Robots")),
                ..process("robot", "1.0.0", &host, "Robot")
            },
            // a history sync package: an output
            RepoEntry {
                category: Some(wyrm_core::named::OrUnknown::of("History sync")),
                ..process("tsdb", "1.0.0", &host, "TSDB")
            },
            // not built for this host: not offered
            process("elsewhere", "1.0.0", "plan9-mips", "Elsewhere"),
        ];
        let rows = rows(&["modbus", "wasm"], &repo, true);
        assert_eq!(rows.len(), 6);
        assert_eq!(field(&rows[0], "id"), "driver:modbus");
        assert_eq!(field(&rows[0], "title"), "Modbus");
        assert_eq!(field(&rows[0], "category"), "Equipment");
        assert_eq!(field(&rows[0], "direction"), "in");
        assert_eq!(
            field(&rows[1], "direction"),
            "in",
            "a driver the manifest lacks"
        );
        assert_eq!(field(&rows[0], "version"), "0.1.0");
        assert_eq!(field(&rows[0], "form"), "builtin");
        assert!(official(&rows[0]));
        assert_eq!(field(&rows[1], "title"), "wasm", "not in the manifest");
        assert!(!official(&rows[1]));
        assert_eq!(field(&rows[2], "id"), "package:alarm");
        assert_eq!(field(&rows[2], "title"), "Alarms");
        assert_eq!(field(&rows[2], "version"), v);
        assert_eq!(field(&rows[2], "form"), "wasm");
        assert_eq!(field(&rows[2], "direction"), "site");
        assert!(official(&rows[2]));
        assert_eq!(field(&rows[3], "version"), "9.0.0");
        assert_eq!(field(&rows[3], "form"), "process");
        assert_eq!(
            field(&rows[3], "title"),
            "alarm-process",
            "never the manifest's"
        );
        assert_eq!(field(&rows[3], "category"), "");
        assert_eq!(field(&rows[3], "direction"), "in");
        assert!(!official(&rows[3]), "another version than the manifest's");
        assert_eq!(field(&rows[4], "category"), "Robots");
        assert_eq!(field(&rows[4], "direction"), "in");
        assert_eq!(field(&rows[5], "direction"), "out");
    }

    /// A repository that is not the official index cannot make a package
    /// official by its name, nor borrow the manifest's description.
    #[test]
    fn a_third_party_index_is_never_official() {
        let host = platform();
        let repo = vec![
            process("modbus", &version_of("modbus"), &host, "Better Modbus"),
            wasm("alarm", &version_of("alarm"), ""),
        ];
        let third = rows(&[], &repo, false);
        assert_eq!(field(&third[0], "title"), "Better Modbus");
        assert_eq!(field(&third[0], "summary"), "");
        assert_eq!(field(&third[0], "link"), "");
        assert!(!official(&third[0]));
        assert_eq!(field(&third[1], "title"), "alarm");
        assert!(!official(&third[1]));
        // the same entries from the official index: official, own title kept
        let from_official = rows(&[], &repo, true);
        assert!(official(&from_official[0]));
        assert_eq!(field(&from_official[0], "title"), "Better Modbus");
        // the wasm form's name with a process zip is not the official form
        let wrong = rows(
            &[],
            &[process("alarm", &version_of("alarm"), &host, "")],
            true,
        );
        assert!(!official(&wrong[0]));
        assert!(is_official_index(
            repository_url(Some("official")).as_deref()
        ));
        assert!(!is_official_index(Some("https://mirror.plant/index.json")));
        assert!(!is_official_index(None));
    }
}
