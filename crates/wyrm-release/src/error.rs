//! Typed errors of releases, the install layout and the guard (audit T7).

use super::*;

/// A file or directory this module could not read, write, rename or sync:
/// the path and the cause, said as `<path>: <cause>`.
#[derive(Debug, thiserror::Error)]
#[error("{}: {source}", .path.display())]
pub struct FileError {
    pub path: PathBuf,
    #[source]
    pub source: std::io::Error,
}

/// A text that may not name a version directory ([`check_version`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("version {0:?}: not a version name")]
pub struct BadVersion(pub String);

/// Which signed document an error is about: the first word of its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Document {
    Release,
    Index,
    Channel,
    /// What lies beside the index of a links release ([`LinksSignature`]).
    LinksSignature,
}

impl std::fmt::Display for Document {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Release => "release",
            Self::Index => "index",
            Self::Channel => "channel",
            Self::LinksSignature => "links index signature",
        })
    }
}

/// What is wrong with the archive a release names for one target
/// ([`ReleaseError::Asset`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AssetFault {
    #[error("file {0:?}: a plain *.tar.gz name")]
    File(String),
    #[error("sha256: 64 lower-case hex digits")]
    Sha256,
    #[error("bin_sha256: 64 lower-case hex digits")]
    BinSha256,
    #[error("size {0}: 1 to {max} bytes", max = MAX_ARCHIVE)]
    Size(u64),
    #[error("url: https:// only")]
    Url,
}

/// Why a release document, an index, a channel file or a release key is
/// refused (audit T7): the signature, the bounds of what was signed, the
/// index sequence. The texts are the ones these errors had as a `String`;
/// they reach the refusals of `sys/~act/update` and `check_updates`,
/// `sys/update_hint` and the output of `wyrmd release …`.
///
/// A detached signature names no key, so "the signature is bad" and "the
/// key is not pinned" are one case: [`Self::NotSigned`]. A release or an
/// index that is refused for its signature was never parsed.
#[derive(Debug, thiserror::Error)]
pub enum ReleaseError {
    #[error(transparent)]
    Version(#[from] BadVersion),
    /// Refused by its length, before the signature is looked at.
    #[error("{what}: more than {max} bytes")]
    TooLarge { what: Document, max: usize },
    /// Nothing can be verified: no key is pinned.
    #[error("no release key is pinned: this build has none and updates.keys is empty")]
    NoPinnedKey,
    /// The signature text holds no line that is an Ed25519 signature.
    #[error("signature: no Ed25519 signature (128 hex digits a line)")]
    NoSignature,
    /// No signature of the text verifies under a pinned key (and the
    /// document's own domain): changed bytes, another key, or a signature
    /// made for the other kind of document.
    #[error("signature: not made by a pinned release key")]
    NotSigned,
    /// A key of `updates.keys` is not hex (a public key: the cause may
    /// quote it).
    #[error("updates.keys: an Ed25519 public key is 64 hex digits")]
    KeyNotHex(#[source] hex::FromHexError),
    /// A key of `updates.keys` is hex of this many bytes, not 32.
    #[error("updates.keys: an Ed25519 public key is 64 hex digits")]
    KeyLength(usize),
    #[error("updates.keys: not an Ed25519 public key")]
    KeyNotEd25519(#[source] ed25519_dalek::SignatureError),
    /// Not JSON of that document (a release and an index are signed all
    /// the same; a channel file carries no signature of its own).
    #[error("{what}: {source}")]
    Json {
        what: Document,
        #[source]
        source: serde_json::Error,
    },
    /// Of a format this version does not read.
    #[error("{what} format {found}: this broker reads format {format}", format = FORMAT)]
    Format { what: Document, found: u32 },
    #[error("version {0:?}: not dotted numbers")]
    NotDotted(String),
    #[error("date or notes: too long")]
    TextTooLong,
    #[error("notes: an https:// URL")]
    NotesUrl,
    #[error("schemas: at most 16 plain names")]
    Schemas,
    #[error("targets: 1 to 64")]
    Targets,
    #[error("target {0:?}: not a plain name")]
    TargetName(String),
    #[error("target {target}: {fault}")]
    Asset { target: String, fault: AssetFault },
    #[error("index: more than {max} releases", max = MAX_RELEASES)]
    TooManyReleases,
    #[error("index: no sequence, or a created that is not a date")]
    IndexHeader,
    /// An entry of a signed index is refused by itself: its own signature
    /// or its bounds.
    #[error("index: an entry is refused: {0}")]
    Entry(#[source] Box<ReleaseError>),
    #[error("index: wyrmd {0} twice")]
    Twice(String),
    #[error("index: the sequence is used up")]
    SequenceUsedUp,
    /// The cause is the `Utf8Error`, not the `FromUtf8Error`: that one keeps
    /// every byte of the document and prints them through `Debug`.
    #[error("a release document is not text")]
    DocumentNotText(#[source] std::str::Utf8Error),
    #[error("index: not text")]
    IndexNotText(#[source] std::str::Utf8Error),
    /// A document could not be written as JSON.
    #[error("{0}")]
    Encode(#[source] serde_json::Error),
    /// A validly signed index older than one this host has read
    /// ([`note_sequence`]).
    #[error(
        "the releases index is older than one this broker has read (sequence {sequence}, \
         read {seen}): an old index was put back"
    )]
    SequenceWentBack { sequence: u64, seen: u64 },
    /// The signature beside a links index is of another index.
    #[error("links index: not the one that was signed")]
    OtherLinksIndex,
    /// A validly signed links index older than one this host has read ([`note_links`]).
    #[error(
        "the links index is older than one this broker has read (sequence {sequence}, read {seen})"
    )]
    LinksWentBack { sequence: u64, seen: u64 },
    /// `update.seen` could not be written.
    #[error(transparent)]
    File(#[from] FileError),
    /// `update.seen` is there and is not a small plain file this broker
    /// reads: the sequence read before is not known, and it is not taken
    /// for 0 ([`seen_sequence`]).
    #[error("{0}: the sequence read before is not known, no index is taken ({help})", help = LAYOUT_HELP)]
    SeenNotRead(#[source] PlainFileError),
    /// `update.seen` is not text.
    #[error(
        "{}: not a sequence number, no index is taken ({help})",
        .path.display(), help = LAYOUT_HELP
    )]
    SeenNotText {
        path: PathBuf,
        #[source]
        source: std::str::Utf8Error,
    },
    /// `update.seen` is text and no `u64`.
    #[error(
        "{}: not a sequence number ({source}), no index is taken ({help})",
        .path.display(), help = LAYOUT_HELP
    )]
    SeenNotNumber {
        path: PathBuf,
        #[source]
        source: std::num::ParseIntError,
    },
}

/// Why a broker may not update to a release ([`Release::compatible`]). The
/// release itself is good; it does not fit this broker.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Incompatible {
    #[error("wyrmd {version} has no build for {target} (it has {has})")]
    NoBuild {
        version: String,
        target: String,
        /// The targets it has, joined with `, `.
        has: String,
    },
    #[error("wyrmd {version} is not newer than {running}: an update never goes down a version")]
    NotNewer { version: String, running: String },
    #[error(
        "wyrmd {version} names the store {store:?}, which this version cannot restore \
         after a failed update: update this broker by hand"
    )]
    UnknownStore { version: String, store: String },
    #[error(
        "wyrmd {version} starts from {min_from} or later; this broker runs {running}: \
         update to {min_from} first"
    )]
    TooOld {
        version: String,
        min_from: String,
        running: String,
    },
    #[error(
        "wyrmd {version} writes SCHEMA {writes} of {store}; this data_dir is at {have}: \
         it cannot be read by an older SCHEMA"
    )]
    OlderSchema {
        version: String,
        store: String,
        writes: u32,
        have: u32,
    },
    #[error("wyrmd {version} does not name the SCHEMA of {store}")]
    SchemaNotNamed { version: String, store: String },
}

/// Where a tar stream ended too early ([`ArchiveError::CutOff`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CutOff {
    #[error("in a header")]
    Header,
    #[error("in {0}")]
    In(String),
    #[error("after {0}")]
    After(String),
}

/// Why one entry of an archive is refused ([`ArchiveError::Entry`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// It uses ustar's prefix field: a path.
    Path,
    HardLink,
    SymbolicLink,
    /// A device or a pipe.
    Device,
    Directory,
    /// Another type flag of a tar header.
    Type(char),
    /// A name with a directory, `..` or other characters.
    NotPlainName,
    /// [`RELEASE_DOC`] or [`RELEASE_SIG`]: files the broker writes.
    Reserved,
    Twice,
}

/// The text of a refused entry after `archive: entry `. The first seven are
/// said with the name as the header has it, quoted (it is not checked yet).
fn entry_said(name: &str, refused: Refused) -> String {
    match refused {
        Refused::Path => format!("{name:?}: a path, not a plain name"),
        Refused::HardLink => format!("{name:?} is a hard link"),
        Refused::SymbolicLink => format!("{name:?} is a symbolic link"),
        Refused::Device => format!("{name:?} is a device or a pipe"),
        Refused::Directory => format!("{name:?} is a directory"),
        Refused::Type(t) => format!("{name:?} has type {t:?}: plain files only"),
        Refused::NotPlainName => {
            format!("{name:?}: not a plain file name (no directories, no `..`)")
        }
        Refused::Reserved => format!("{name}: the name of a file the broker writes"),
        Refused::Twice => format!("{name} twice"),
    }
}

/// Why an archive is not unpacked ([`unpack`]) or not made ([`pack`]). What
/// the signed release says of the archive ([`Self::SizeMismatch`],
/// [`Self::HashMismatch`], [`Self::BinaryMismatch`]), what the archive holds
/// (the variants whose text starts with `archive: `) and a file of this host
/// ([`Self::File`]) are different cases. The texts are the ones these errors
/// had as a `String`; they reach `sys/update_last` and the refusals of
/// `sys/~act/update`.
#[derive(Debug, thiserror::Error)]
pub enum ArchiveError {
    #[error(transparent)]
    Version(#[from] BadVersion),
    /// A file of this host: the archive, the directory it is unpacked into.
    #[error(transparent)]
    File(#[from] FileError),
    #[error("the archive has {size} bytes, the release says {want}")]
    SizeMismatch { size: u64, want: u64 },
    #[error("the archive's SHA-256 is not the one of the release")]
    HashMismatch,
    #[error("the archive has more than {max} bytes", max = MAX_ARCHIVE)]
    TooLarge,
    /// The archive is the one of the release; the binary in it is not.
    #[error("the binary in the archive is not the one of the release (SHA-256)")]
    BinaryMismatch,
    /// The gzip or tar stream could not be read (a bad gzip stream too).
    #[error("archive: {0}")]
    Read(#[source] std::io::Error),
    #[error("archive: it ends without an end mark")]
    NoEndMark,
    #[error("archive: cut off {0}")]
    CutOff(CutOff),
    #[error("archive: bad header checksum")]
    BadChecksum,
    #[error("archive: a name is not UTF-8")]
    NameNotUtf8(#[source] std::str::Utf8Error),
    /// `name`: the name as it is said (at most 64 characters of the
    /// header's; the plain name for `Reserved` and `Twice`).
    #[error("archive: entry {}", entry_said(.name, *.refused))]
    Entry { name: String, refused: Refused },
    #[error("archive: more than {max} files", max = MAX_FILES)]
    TooManyFiles,
    #[error("archive: bad size")]
    BadSize,
    #[error("archive: {name} has {size} bytes, more than {max}")]
    EntryTooLarge { name: String, size: u64, max: u64 },
    #[error("archive: {bin} is not an executable file", bin = BIN)]
    NotExecutable,
    #[error("archive: data after its end")]
    DataAfterEnd,
    #[error("archive: no {bin} in it", bin = BIN)]
    NoBinary,
    /// [`pack`]: the binary to pack is empty or too large.
    #[error("{}: 1 to {max} bytes", .0.display(), max = MAX_BINARY)]
    BinarySize(PathBuf),
    /// [`pack`]: an extra file that may not go into an archive.
    #[error("{0}: not a small file with a plain name")]
    Extra(String),
}

/// A small file that must be a plain file (no link) could not be read.
#[derive(Debug, thiserror::Error)]
pub enum PlainFileError {
    #[error(transparent)]
    File(#[from] FileError),
    /// A link, a directory, or more than `max` bytes.
    #[error("{}: not a plain file of at most {max} bytes", .path.display())]
    NotPlain { path: PathBuf, max: u64 },
}

/// Why the binary of a version is not one this host may run
/// ([`LayoutError::NotVerified`]).
#[derive(Debug, thiserror::Error)]
pub enum Unverified {
    /// The kept release document or its signature is not there as a plain
    /// file.
    #[error(transparent)]
    File(#[from] PlainFileError),
    #[error("signature: not text")]
    SignatureNotText(#[source] std::str::Utf8Error),
    /// The kept release document is refused: its signature or its bounds.
    #[error(transparent)]
    Release(#[from] ReleaseError),
    /// A signed release of another version was put into the directory.
    #[error("its release document is of wyrmd {0}")]
    OtherVersion(String),
    #[error("its release has no build for this host")]
    NoBuild,
    /// The release is good and names another binary than the one on disk.
    #[error("the binary is not the one its signed release names")]
    BinaryMismatch,
    /// No signed release names the binary (`release`), and whether it was
    /// put there by hand cannot be told: `bin/trusted.json` is not read.
    #[error("{release}; and {trusted}: no version put there by hand is trusted")]
    TrustedNotRead {
        trusted: TrustedError,
        #[source]
        release: Box<Unverified>,
    },
}

/// `bin/trusted.json` is there and is not the list of versions put there by
/// hand ([`Layout::trusted_list`]).
#[derive(Debug, thiserror::Error)]
pub enum TrustedError {
    /// Not readable, a link, a directory, or over 1 MiB.
    #[error(transparent)]
    File(#[from] PlainFileError),
    #[error("{}: not a list of versions with the SHA-256 of each binary: {source}", .path.display())]
    Json {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },
}

/// Why the install layout, a version in it, `update.json` or the guard is
/// refused or could not be changed (audit T7). The texts are the ones these
/// errors had as a `String`; they reach `sys/update_hint`, `sys/update_last`,
/// the refusals of `sys/~act/update` and what `wyrmd update-guard`,
/// `guard-refresh` and `install-layout` print.
#[derive(Debug, thiserror::Error)]
pub enum LayoutError {
    #[error(transparent)]
    Version(#[from] BadVersion),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    PlainFile(#[from] PlainFileError),
    /// The binary of `version` is neither named by a kept signed release
    /// nor put there by hand: it is never started.
    #[error("wyrmd {version} in {} is not verified: {why}", .dir.display())]
    NotVerified {
        version: String,
        dir: PathBuf,
        #[source]
        why: Box<Unverified>,
    },
    /// The binary of a version is a link or is not there.
    #[error("{}: not a plain file", .0.display())]
    BinaryNotPlain(PathBuf),
    /// `current` is no link to `versions/<v>`.
    #[error("{}: not a link to a version", .0.display())]
    CurrentNotVersion(PathBuf),
    #[error("updates.mode \"self\" works on Linux and macOS only")]
    Unsupported,
    #[error(
        "updates.mode \"self\": this broker runs {}, not \
         <prefix>/versions/{version}/{bin} ({help}; `wyrmd install-layout <prefix>` makes it)",
        .exe.display(), bin = BIN, help = LAYOUT_HELP
    )]
    NotInLayout { exe: PathBuf, version: String },
    #[error(
        "updates.mode \"self\": {} is not a symbolic link to versions/{version} ({help})",
        .current.display(), help = LAYOUT_HELP
    )]
    CurrentNotLink { current: PathBuf, version: String },
    #[error("updates.mode \"self\": no guard at {} ({help})", .0.display(), help = LAYOUT_HELP)]
    NoGuard(PathBuf),
    #[error("{}: no prefix", .0.display())]
    NoPrefix(PathBuf),
    #[error("{}: the guard runs as <prefix>/bin/{guard}", .0.display(), guard = GUARD)]
    NotGuard(PathBuf),
    #[error("{}: no such version", .0.display())]
    NoSuchVersion(PathBuf),
    #[error("the layout of a self-updating broker needs Linux or macOS")]
    InstallUnsupported,
    /// `install-layout`: the packages of the broker's own apps are not beside the binary.
    #[error(
        "{}: not here: this binary runs these apps from their packages; unpack the whole \
         archive and run it from there",
        .0.join(", ")
    )]
    AppPackages(Vec<String>),
    #[error("{}: another binary of version {version} is there", .path.display())]
    OtherBinary { path: PathBuf, version: String },
    /// `update.json` or `trusted.json` could not be written as JSON.
    #[error("{0}")]
    Encode(#[source] serde_json::Error),
    /// `bin/trusted.json` is there and cannot be read: [`Layout::trust`]
    /// does not write it again without the versions it named.
    #[error("{0}: it is not written again, it may name other versions ({help})", help = LAYOUT_HELP)]
    TrustedNotRead(#[source] TrustedError),
    /// The guard starts nothing: the current version is not verified
    /// (the cause) and no other version of the update is.
    #[error(
        "{0}. Nothing is started: a broker in updates.mode \"self\" runs only a binary \
         that a pinned release key signed or that `wyrmd install-layout` put there"
    )]
    NothingVerified(#[source] Box<LayoutError>),
}

/// Why the control plane was not put back from the pre-update backup
/// ([`restore_control`]).
#[derive(Debug, thiserror::Error)]
pub enum RestoreError {
    /// The backup could not be opened or a file of it not taken out.
    #[error("{0}")]
    Backup(#[source] wyrm_backup::backup::ReadError),
    #[error("not a broker backup")]
    NotBroker,
    #[error("not sealed for this broker")]
    NotSealedForBroker,
    /// `secrets.key` could not be read.
    #[error("secrets.key: not readable")]
    SecretsKey(#[source] std::io::Error),
    /// `secrets.key` is not hex. The cause is not kept: it quotes a
    /// character of the key.
    #[error("secrets.key: not readable")]
    SecretsKeyNotHex,
    /// The manifest's MAC is not made with this broker's key, or the
    /// manifest was changed.
    #[error("its manifest is not this broker's: {0}")]
    Manifest(#[source] wyrm_backup::backup::KeyError),
    #[error("the backup has no control section")]
    NoControl,
    #[error("{0}: not a control-plane store")]
    UnknownStore(String),
    #[error("{0}: not a file of a WAL store")]
    NotWalFile(String),
    #[error("the backup does not hold the store {0}")]
    StoreMissing(String),
    #[error(transparent)]
    File(#[from] FileError),
}

/// Why a binary gave no output to use ([`run_binary`]).
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// It could not be started or waited for.
    #[error(transparent)]
    File(#[from] FileError),
    #[error("{}: no answer in {secs} s", .bin.display())]
    Timeout {
        bin: PathBuf,
        secs: u64,
        #[source]
        source: tokio::time::error::Elapsed,
    },
    /// It ended with another status than 0; `said`: the end of what it
    /// wrote.
    #[error("{} ({status}): {said}", .bin.display())]
    Failed {
        bin: PathBuf,
        status: std::process::ExitStatus,
        said: String,
    },
}
