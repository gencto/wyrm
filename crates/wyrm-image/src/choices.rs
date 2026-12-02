//! A person's choices as the files of a config region (ADR 0051 §4): what the image builder
//! page asks (a site, the network, the links, the time zone, NTP, SSH keys) and what
//! `wyr image build --choices` reads, turned into [`ConfigFiles`] the device takes.
//!
//! The page and `wyr` call the same [`Choices::files`], so the same choices and the same
//! setup hash give the same region, byte for byte. What a person typed reaches a file only
//! as a JSON string literal (`wyrmd.json5`, `seed.json`), as a parsed IPv4 address (the
//! UCI text of `network`) or as a file of its own that the device checks (`timezone`,
//! `ntp`, `authorized_keys`); the result has passed [`ConfigFiles::check`].

use std::collections::BTreeSet;
use std::net::Ipv4Addr;

use serde::{Deserialize, Serialize};
use wyrm_core::hex;

use crate::index::{ImageEntry, IndexError, Lan};
use crate::region::{ConfigFiles, SEED_DIR, SETUP_FILE};
use crate::{ImageError, DATA_DIR};

/// The format name of a choices file.
pub const CHOICES_FORMAT: &str = "wyrm-choices/1";
/// Where the gateway of a board listens: every address, on the port the device's firewall
/// opens (`allow wyrm_gateway tcp 8445` of `90-wyrm-host`). The device reads no port from
/// the configuration, so another port would never be reached.
pub const GATEWAY_LISTEN: &str = "0.0.0.0:8445";
/// The format name of the seed list the device's broker reads.
const SEED_FORMAT: &str = "wyrm-seed/1";

wyrm_core::name_enum! {
    /// The broker's own links: each is a section `<id>: { enabled }` of `wyrmd.json5`.
    enum Service as "broker service" without codec {
        Scheduler => "scheduler",
        Alarm => "alarm",
        Dql => "dql",
        Uplink => "uplink",
    }
}

/// The id of the broker's storage link: no link of `links` may take it.
const STORAGE_LINK: &str = "storage";

/// What a person chose for one board image (`wyrm-choices/1`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "ChoicesFile", into = "ChoicesFile")]
pub struct Choices {
    /// The site name.
    pub site: String,
    /// The network of the interface `lan`.
    pub network: Network,
    /// The ids of the chosen links, from the catalog. The order does not matter, and an id
    /// twice is one.
    pub links: Vec<String>,
    /// The IANA name of the time zone. Without it (or empty): UTC.
    pub timezone: Option<String>,
    /// NTP servers. Without them: those of DHCP, then OpenWrt's pool.
    pub ntp: Vec<String>,
    /// SSH public keys for `root`, as the text of `authorized_keys`. Without them (or
    /// blank): no SSH login.
    pub ssh_keys: Option<String>,
}

/// The JSON of [`Choices`], with its format name.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ChoicesFile {
    format: String,
    site: String,
    network: Network,
    #[serde(default)]
    links: Vec<String>,
    #[serde(default)]
    timezone: Option<String>,
    #[serde(default)]
    ntp: Vec<String>,
    #[serde(default)]
    ssh_keys: Option<String>,
}

/// A choices file of another format (the text is the format it names). Its message is the
/// cause alone: [`Choices::parse`] puts it into [`ChoicesError::Format`].
#[derive(Debug, thiserror::Error)]
#[error("the format is `{0}`, this build reads `{CHOICES_FORMAT}`")]
struct OtherFormat(String);

impl TryFrom<ChoicesFile> for Choices {
    type Error = OtherFormat;

    fn try_from(file: ChoicesFile) -> Result<Self, OtherFormat> {
        if file.format != CHOICES_FORMAT {
            return Err(OtherFormat(file.format));
        }
        Ok(Self {
            site: file.site,
            network: file.network,
            links: file.links,
            timezone: file.timezone,
            ntp: file.ntp,
            ssh_keys: file.ssh_keys,
        })
    }
}

impl From<Choices> for ChoicesFile {
    fn from(c: Choices) -> Self {
        Self {
            format: CHOICES_FORMAT.to_owned(),
            site: c.site,
            network: c.network,
            links: c.links,
            timezone: c.timezone,
            ntp: c.ntp,
            ssh_keys: c.ssh_keys,
        }
    }
}

/// The network of the device: a DHCP client, or a static IPv4 address on `lan`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "lowercase", deny_unknown_fields)]
pub enum Network {
    /// The device asks DHCP for its address (OpenWrt's `lan` as the image has it). No
    /// field beside `mode`: the empty struct makes serde refuse one, as for `static`
    /// (issue #232); the JSON is `{"mode": "dhcp"}` as before.
    Dhcp {},
    /// A fixed address.
    Static {
        /// The device's IPv4 address, `192.168.1.20`.
        address: String,
        /// The length of the network prefix, 1 to 32 (24 is `255.255.255.0`).
        prefix: u8,
        /// The default gateway, in the device's network.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gateway: Option<String>,
        /// DNS servers, IPv4 addresses.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        dns: Vec<String>,
    },
}

/// The links an image offers: built from `links/official.json` and the packages the image
/// carries in its seed directory. Fields this build does not know are passed over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Catalog {
    /// The links, in the order they are written.
    pub links: Vec<CatalogLink>,
}

/// One link of a [`Catalog`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CatalogLink {
    /// The link id.
    pub id: String,
    /// How the image runs it.
    pub form: LinkForm,
    /// The driver of a [`LinkForm::Builtin`] link.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub driver: Option<String>,
    /// The package zip of a [`LinkForm::Seed`] link, a plain name in the seed directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
}

/// How an image runs a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkForm {
    /// A driver built into `wyrmd`: an entry of `links`.
    Builtin,
    /// One of the broker's own links, switched on or off by its section.
    Service,
    /// A package the image carries, installed at the first start (`seed.json`).
    Seed,
}

/// Why choices are refused. Each message is a sentence for the person who chose.
#[derive(Debug, thiserror::Error)]
pub enum ChoicesError {
    /// The choices are not a `wyrm-choices/1` JSON (the text says what is wrong).
    #[error("the choices cannot be read: {0}")]
    Format(String),
    /// A chosen link is not in the catalog, or its entry is one the broker refuses.
    #[error("the link `{0}` is not one this image offers")]
    UnknownLink(String),
    /// A static address on a board whose entry names no network ports.
    #[error("this board's image does not say which network ports it has: choose DHCP")]
    NoLan,
    /// An address that is no IPv4 address the device can take.
    #[error("`{0}` is refused: write an IPv4 address as four numbers 0 to 255 (192.168.1.20); the device's address is no network, broadcast, loopback, multicast, link-local (169.254.0.0/16) or reserved (240.0.0.0/4) address, and the gateway is another such address in the device's network")]
    BadAddress(String),
    /// A prefix outside 1 to 32.
    #[error("the prefix /{0} is refused: it is 1 to 32 (24 is 255.255.255.0)")]
    BadPrefix(u8),
    /// The files are refused by the device's rules (a site, a time zone, NTP servers).
    #[error("{0}")]
    Device(ImageError),
}

/// A text as a JSON string literal: quotes, backslashes and control characters escaped.
fn literal(text: &str) -> String {
    serde_json::Value::String(text.to_owned()).to_string()
}

/// A package file name the broker opens in the seed directory: not empty, no separator,
/// not starting with `.`.
fn plain_file(name: &str) -> bool {
    !name.is_empty() && !name.starts_with('.') && !name.contains(['/', '\\'])
}

/// A link id the broker takes for a new link: a key segment that is not one of its own.
fn link_id(id: &str) -> bool {
    wyrm_core::keyspace::validate_segment(id).is_ok()
        && id != STORAGE_LINK
        && Service::from_name(id).is_none()
}

/// The chosen links of the catalog, in the catalog's order, each id once.
struct Picked<'a> {
    builtin: Vec<(&'a str, &'a str)>,
    seed: Vec<(&'a str, &'a str)>,
    /// Every service of the catalog, with whether it was chosen.
    services: Vec<(Service, bool)>,
}

/// The chosen links of `catalog`. A chosen id the catalog lacks, or whose entry the broker
/// would refuse (a built-in link without a driver or with a broker's id, a seed without a
/// plain file, a service the broker has no section for), is [`ChoicesError::UnknownLink`].
fn pick<'a>(chosen: &BTreeSet<&str>, catalog: &'a Catalog) -> Result<Picked<'a>, ChoicesError> {
    let mut seen = BTreeSet::new();
    let mut picked = Picked {
        builtin: Vec::new(),
        seed: Vec::new(),
        services: Vec::new(),
    };
    for link in &catalog.links {
        let id = link.id.as_str();
        if !seen.insert(id) {
            continue;
        }
        let on = chosen.contains(id);
        let unknown = || ChoicesError::UnknownLink(id.to_owned());
        match link.form {
            LinkForm::Service => match Service::from_name(id) {
                Some(service) => picked.services.push((service, on)),
                None if on => return Err(unknown()),
                None => {}
            },
            _ if !on => {}
            LinkForm::Builtin => match link.driver.as_deref() {
                Some(driver) if link_id(id) => picked.builtin.push((id, driver)),
                _ => return Err(unknown()),
            },
            LinkForm::Seed => match link.file.as_deref() {
                Some(file) if link_id(id) && plain_file(file) => picked.seed.push((id, file)),
                _ => return Err(unknown()),
            },
        }
    }
    if let Some(id) = chosen.iter().find(|id| !seen.contains(*id)) {
        return Err(ChoicesError::UnknownLink((*id).to_owned()));
    }
    Ok(picked)
}

/// `wyrmd.json5` of the image: every string a JSON literal.
fn wyrmd_json5(site: &str, picked: &Picked<'_>) -> String {
    let mut out = String::from("// wyrmd.json5, made by the WYRM image builder\n{\n");
    let mut line = |text: String| {
        out.push_str("  ");
        out.push_str(&text);
        out.push('\n');
    };
    line(format!("site: {},", literal(site)));
    line(format!("data_dir: {},", literal(DATA_DIR)));
    line(
        "// the certificate comes from the site CA; the first admin from the setup code".to_owned(),
    );
    line(format!(
        "gateway: {{ listen: {}, tls: \"site_ca\", setup_file: {} }},",
        literal(GATEWAY_LISTEN),
        literal(SETUP_FILE)
    ));
    line("updates: { mode: \"off\" },".to_owned());
    let seed_dir = if picked.seed.is_empty() {
        String::new()
    } else {
        format!(", seed_dir: {}", literal(SEED_DIR))
    };
    line(format!(
        "packages: {{ repository: \"official\"{seed_dir} }},"
    ));
    for (service, on) in &picked.services {
        line(format!("{}: {{ enabled: {on} }},", service.name()));
    }
    if picked.builtin.is_empty() {
        line("links: {},".to_owned());
    } else {
        line("links: {".to_owned());
        for (id, driver) in &picked.builtin {
            line(format!(
                "  {}: {{ driver: {} }},",
                literal(id),
                literal(driver)
            ));
        }
        line("},".to_owned());
    }
    out.push_str("}\n");
    out
}

/// `seed.json`: the chosen packages, none accepted on the person's behalf.
fn seed_json(seed: &[(&str, &str)]) -> String {
    let mut out = format!(
        "{{\n  \"format\": {},\n  \"links\": [\n",
        literal(SEED_FORMAT)
    );
    for (i, (id, file)) in seed.iter().enumerate() {
        let comma = if i + 1 < seed.len() { "," } else { "" };
        out.push_str(&format!(
            "    {{ \"link\": {}, \"file\": {}, \"accept\": false }}{comma}\n",
            literal(id),
            literal(file)
        ));
    }
    out.push_str("  ]\n}\n");
    out
}

/// An IPv4 address as written; anything else is [`ChoicesError::BadAddress`].
fn ipv4(text: &str) -> Result<Ipv4Addr, ChoicesError> {
    text.parse()
        .map_err(|_e: std::net::AddrParseError| ChoicesError::BadAddress(text.to_owned()))
}

/// An address a host of a LAN is given by hand: not unspecified, loopback, multicast or
/// broadcast, not link-local (169.254.0.0/16: DHCP's fallback, never set by hand) and not
/// reserved (240.0.0.0/4: no stack routes it). Decided in issue #232.
fn unicast(a: Ipv4Addr) -> bool {
    let reserved = a.octets()[0] >= 240;
    !(a.is_unspecified()
        || a.is_loopback()
        || a.is_multicast()
        || a.is_broadcast()
        || a.is_link_local()
        || reserved)
}

/// The UCI text of `network` for a static address: OpenWrt's loopback, the bridge of the
/// board's ports when it has one, and `lan` on it.
fn network(
    lan: &Lan,
    address: &str,
    prefix: u8,
    gateway: Option<&str>,
    dns: &[String],
) -> Result<String, ChoicesError> {
    if !(1..=32).contains(&prefix) {
        return Err(ChoicesError::BadPrefix(prefix));
    }
    let shift = 32 - u32::from(prefix);
    let mask = u32::MAX.checked_shl(shift).unwrap_or(0);
    let addr = ipv4(address)?;
    let host = u32::from(addr) & !mask;
    // on a /31 and a /32 every address is a host's
    let edge = prefix <= 30 && (host == 0 || host == !mask);
    if !unicast(addr) || edge {
        return Err(ChoicesError::BadAddress(address.to_owned()));
    }
    let gateway = gateway
        .map(|text| {
            let gw = ipv4(text)?;
            let same_net = u32::from(gw) & mask == u32::from(addr) & mask;
            if gw == addr || !same_net || !unicast(gw) {
                return Err(ChoicesError::BadAddress(text.to_owned()));
            }
            Ok(gw)
        })
        .transpose()?;
    let dns = dns.iter().map(|d| ipv4(d)).collect::<Result<Vec<_>, _>>()?;

    let mut out = String::from(
        "config interface 'loopback'\n\toption device 'lo'\n\toption proto 'static'\n\
         \toption ipaddr '127.0.0.1'\n\toption netmask '255.0.0.0'\n\n",
    );
    let device = match lan {
        Lan::Device { device } => device,
        Lan::Bridge { bridge, ports } => {
            out.push_str(&format!(
                "config device\n\toption name '{bridge}'\n\toption type 'bridge'\n"
            ));
            for port in ports {
                out.push_str(&format!("\tlist ports '{port}'\n"));
            }
            out.push('\n');
            bridge
        }
    };
    out.push_str(&format!(
        "config interface 'lan'\n\toption device '{device}'\n\toption proto 'static'\n\
         \toption ipaddr '{addr}'\n\toption netmask '{}'\n",
        Ipv4Addr::from(mask)
    ));
    if let Some(gw) = gateway {
        out.push_str(&format!("\toption gateway '{gw}'\n"));
    }
    for d in dns {
        out.push_str(&format!("\tlist dns '{d}'\n"));
    }
    Ok(out)
}

impl Choices {
    /// Reads choices from their JSON (`wyrm-choices/1`): an unknown field, a missing one or
    /// another format is [`ChoicesError::Format`].
    pub fn parse(text: &str) -> Result<Self, ChoicesError> {
        serde_json::from_str(text).map_err(|e| ChoicesError::Format(e.to_string()))
    }

    /// The files of the config region for these choices on the board of `entry`, with the
    /// links of `catalog` and the SHA-256 of a setup code. The result has passed
    /// [`ConfigFiles::check`]: what the device refuses is [`ChoicesError::Device`].
    pub fn files(
        &self,
        entry: &ImageEntry,
        catalog: &Catalog,
        setup_hash: &[u8; 32],
    ) -> Result<ConfigFiles, ChoicesError> {
        let chosen: BTreeSet<&str> = self.links.iter().map(String::as_str).collect();
        let picked = pick(&chosen, catalog)?;
        let network = match &self.network {
            Network::Dhcp {} => None,
            Network::Static {
                address,
                prefix,
                gateway,
                dns,
            } => {
                let lan = entry.lan.as_ref().ok_or(ChoicesError::NoLan)?;
                if !lan.is_plain() {
                    let bad = IndexError::BadLan(entry.board.clone());
                    return Err(ChoicesError::Device(bad.into()));
                }
                Some(network(lan, address, *prefix, gateway.as_deref(), dns)?)
            }
        };
        let timezone = self
            .timezone
            .as_deref()
            .map(str::trim)
            .filter(|tz| !tz.is_empty())
            .map(|tz| format!("{tz}\n"));
        let ntp: String = self
            .ntp
            .iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(|s| format!("{s}\n"))
            .collect();
        let authorized_keys = self
            .ssh_keys
            .as_deref()
            .filter(|keys| !keys.trim().is_empty())
            .map(|keys| {
                if keys.ends_with('\n') {
                    keys.to_owned()
                } else {
                    format!("{keys}\n")
                }
            });
        let files = ConfigFiles {
            wyrmd_json5: wyrmd_json5(&self.site, &picked),
            network,
            seed_json: (!picked.seed.is_empty()).then(|| seed_json(&picked.seed)),
            setup: Some(hex::encode(setup_hash)),
            authorized_keys,
            timezone,
            ntp: (!ntp.is_empty()).then_some(ntp),
        };
        files.check().map_err(ChoicesError::Device)?;
        Ok(files)
    }
}

#[cfg(test)]
mod tests;
