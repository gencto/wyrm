use super::testkit::{tar_entry, tar_gz};
use super::*;

/// `update.json` as an older broker wrote it, its `state` and `role` text.
fn old_update_json(state: &str, role: &str) -> String {
    format!(
        r#"{{
  "from": "0.9.0",
  "to": "1.0.0",
  "state": "{state}",
  "attempts": 1,
  "trial_s": 180,
  "ran_s": 40,
  "deadline": 1794564900,
  "stores": [
    "state",
    "users"
  ],
  "starts": 0,
  "settled": false,
  "expired_starts": 0,
  "backup_id": "20261113t101502z",
  "backup": "plant-20261113t101502z.wyrm-backup",
  "backup_sha256": "ab",
  "from_schemas": {{
    "state": 20
  }},
  "to_schemas": {{}},
  "links": [],
  "by": "user:admin",
  "started": 1794564720,
  "failed": "",
  "rollback": "",
  "reason": "",
  "ended": 0,
  "keep_until": 0,
  "restored": false,
  "audited": false,
  "role": "{role}",
  "without_s": 3
}}"#
    )
}

/// Review T5: `UpdateFile.state` and `role` were `String`s matched by hand in the guard.
/// Typed, a file an older broker wrote loads and is saved as the same bytes; a state
/// this build does not know does not load (the guard then starts the current version,
/// as without a file).
#[test]
fn update_files_keep_their_bytes() {
    for state in UpdateState::NAMES {
        for role in ["", "active", "standby"] {
            let text = old_update_json(state, role);
            let u: UpdateFile = serde_json::from_str(&text).unwrap();
            assert_eq!(u.state.name(), *state);
            assert_eq!(u.role.map_or("", UpdateRole::name), role);
            assert_eq!(serde_json::to_string_pretty(&u).unwrap(), text);
        }
    }
    let dir = scratch("update-json-unknown");
    std::fs::create_dir_all(&dir).unwrap();
    for (state, role) in [("paused", "active"), ("trial", "witness"), ("Trial", "")] {
        std::fs::write(dir.join(STATE_FILE), old_update_json(state, role)).unwrap();
        assert!(UpdateFile::load(&dir).is_none(), "{state} {role}");
    }
    std::fs::write(dir.join(STATE_FILE), old_update_json("confirmed", "")).unwrap();
    assert_eq!(
        UpdateFile::load(&dir).unwrap().state,
        UpdateState::Confirmed
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Is it this refusal of one entry of an archive?
fn entry(want: Refused) -> impl Fn(&ArchiveError) -> bool {
    move |e| matches!(e, ArchiveError::Entry { refused, .. } if *refused == want)
}

/// Why a version is not verified, if that is the error.
fn unverified(e: &LayoutError) -> Option<&Unverified> {
    match e {
        LayoutError::NotVerified { why, .. } => Some(why),
        _ => None,
    }
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("wyrm-release-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn key(n: u8) -> SigningKey {
    SigningKey::from_bytes(&[n; 32])
}

/// The texts are the ones these errors had as a `String` (audit T7): they
/// are what `sys/update_last`, `sys/update_hint`, the refusals of
/// `sys/~act/update`, the audit journal and the command line say.
#[test]
fn the_errors_say_what_they_said_as_text() {
    fn io_err() -> std::io::Error {
        std::io::Error::other("no")
    }
    fn file() -> FileError {
        io(Path::new("/p/f"), io_err())
    }
    fn not_text() -> std::str::Utf8Error {
        String::from_utf8(vec![0xff]).unwrap_err().utf8_error()
    }
    fn json() -> serde_json::Error {
        serde_json::from_slice::<Release>(b"{").unwrap_err()
    }
    let json_said = json().to_string();
    let said = |e: &dyn std::fmt::Display, want: &str| assert_eq!(e.to_string(), want);
    let p = || PathBuf::from("/p/f");

    said(&file(), "/p/f: no");
    said(
        &BadVersion("a/b".into()),
        "version \"a/b\": not a version name",
    );

    use Document::{Channel as C, Index as I, Release as Rel};
    use ReleaseError as R;
    said(
        &R::Version(BadVersion("x".into())),
        "version \"x\": not a version name",
    );
    for (what, max, want) in [
        (Rel, MAX_RELEASE, "release: more than 262144 bytes"),
        (I, MAX_RELEASE * 4, "index: more than 1048576 bytes"),
        (C, MAX_CHANNEL, "channel: more than 2621440 bytes"),
    ] {
        said(&R::TooLarge { what, max }, want);
    }
    said(
        &R::NoPinnedKey,
        "no release key is pinned: this build has none and updates.keys is empty",
    );
    said(
        &R::NoSignature,
        "signature: no Ed25519 signature (128 hex digits a line)",
    );
    said(&R::NotSigned, "signature: not made by a pinned release key");
    let hex_digits = "updates.keys: an Ed25519 public key is 64 hex digits";
    said(&pinned_keys(&["zz".into()]).unwrap_err(), hex_digits);
    said(&pinned_keys(&["abcd".into()]).unwrap_err(), hex_digits);
    assert!(matches!(pinned_keys(&["zz".into()]), Err(R::KeyNotHex(_))));
    assert!(matches!(
        pinned_keys(&["abcd".into()]),
        Err(R::KeyLength(2))
    ));
    // 32 bytes that are no point of the curve
    let no_point = (0u8..=255)
        .map(|b| hex::encode([b; 32]))
        .find_map(|k| pinned_keys(&[k]).err())
        .unwrap();
    assert!(matches!(no_point, R::KeyNotEd25519(_)), "{no_point}");
    said(&no_point, "updates.keys: not an Ed25519 public key");
    for (what, word) in [(Rel, "release"), (I, "index"), (C, "channel")] {
        said(
            &R::Json {
                what,
                source: json(),
            },
            &format!("{word}: {json_said}"),
        );
        said(
            &R::Format { what, found: 2 },
            &format!("{word} format 2: this broker reads format 1"),
        );
    }
    said(
        &R::NotDotted("1x".into()),
        "version \"1x\": not dotted numbers",
    );
    said(&R::TextTooLong, "date or notes: too long");
    said(&R::NotesUrl, "notes: an https:// URL");
    said(&R::Schemas, "schemas: at most 16 plain names");
    said(&R::Targets, "targets: 1 to 64");
    said(
        &R::TargetName("a b".into()),
        "target \"a b\": not a plain name",
    );
    for (fault, want) in [
        (
            AssetFault::File("x.zip".into()),
            "target t: file \"x.zip\": a plain *.tar.gz name",
        ),
        (
            AssetFault::Sha256,
            "target t: sha256: 64 lower-case hex digits",
        ),
        (
            AssetFault::BinSha256,
            "target t: bin_sha256: 64 lower-case hex digits",
        ),
        (
            AssetFault::Size(0),
            "target t: size 0: 1 to 536870912 bytes",
        ),
        (AssetFault::Url, "target t: url: https:// only"),
    ] {
        said(
            &R::Asset {
                target: "t".into(),
                fault,
            },
            want,
        );
    }
    said(&R::TooManyReleases, "index: more than 256 releases");
    said(
        &R::IndexHeader,
        "index: no sequence, or a created that is not a date",
    );
    said(
        &R::Entry(Box::new(R::NotSigned)),
        "index: an entry is refused: signature: not made by a pinned release key",
    );
    said(&R::Twice("0.2.0".into()), "index: wyrmd 0.2.0 twice");
    said(&R::SequenceUsedUp, "index: the sequence is used up");
    said(
        &R::DocumentNotText(not_text()),
        "a release document is not text",
    );
    said(&R::IndexNotText(not_text()), "index: not text");
    said(&R::Encode(json()), &json_said);
    said(
        &R::SequenceWentBack {
            sequence: 8,
            seen: 9,
        },
        "the releases index is older than one this broker has read (sequence 8, \
             read 9): an old index was put back",
    );
    said(&R::File(file()), "/p/f: no");
    // issue 184: `update.seen` that is there and cannot be told
    said(
        &R::SeenNotRead(PlainFileError::File(file())),
        "/p/f: no: the sequence read before is not known, no index is taken \
             (docs/operations.md §2 \"A broker that updates itself\")",
    );
    said(
        &R::SeenNotRead(PlainFileError::NotPlain { path: p(), max: 32 }),
        "/p/f: not a plain file of at most 32 bytes: the sequence read before is not \
             known, no index is taken (docs/operations.md §2 \"A broker that updates itself\")",
    );
    said(
        &R::SeenNotText {
            path: p(),
            source: not_text(),
        },
        "/p/f: not a sequence number, no index is taken \
             (docs/operations.md §2 \"A broker that updates itself\")",
    );
    said(
        &R::SeenNotNumber {
            path: p(),
            source: "nine".parse::<u64>().unwrap_err(),
        },
        "/p/f: not a sequence number (invalid digit found in string), no index is taken \
             (docs/operations.md §2 \"A broker that updates itself\")",
    );

    let v = || "0.2.0".to_owned();
    said(
        &Incompatible::NoBuild {
            version: v(),
            target: "a".into(),
            has: "b, c".into(),
        },
        "wyrmd 0.2.0 has no build for a (it has b, c)",
    );
    said(
        &Incompatible::NotNewer {
            version: v(),
            running: "0.3.0".into(),
        },
        "wyrmd 0.2.0 is not newer than 0.3.0: an update never goes down a version",
    );
    said(
        &Incompatible::UnknownStore {
            version: v(),
            store: "ledger".into(),
        },
        "wyrmd 0.2.0 names the store \"ledger\", which this version cannot restore \
             after a failed update: update this broker by hand",
    );
    said(
        &Incompatible::TooOld {
            version: v(),
            min_from: "0.1.5".into(),
            running: "0.1.0".into(),
        },
        "wyrmd 0.2.0 starts from 0.1.5 or later; this broker runs 0.1.0: update to 0.1.5 first",
    );
    said(
        &Incompatible::OlderSchema {
            version: v(),
            store: "registry".into(),
            writes: 18,
            have: 19,
        },
        "wyrmd 0.2.0 writes SCHEMA 18 of registry; this data_dir is at 19: \
             it cannot be read by an older SCHEMA",
    );
    said(
        &Incompatible::SchemaNotNamed {
            version: v(),
            store: "audit".into(),
        },
        "wyrmd 0.2.0 does not name the SCHEMA of audit",
    );

    use ArchiveError as A;
    said(
        &A::Version(BadVersion("x".into())),
        "version \"x\": not a version name",
    );
    said(&A::File(file()), "/p/f: no");
    said(
        &A::SizeMismatch { size: 5, want: 6 },
        "the archive has 5 bytes, the release says 6",
    );
    said(
        &A::HashMismatch,
        "the archive's SHA-256 is not the one of the release",
    );
    said(&A::TooLarge, "the archive has more than 536870912 bytes");
    said(
        &A::BinaryMismatch,
        "the binary in the archive is not the one of the release (SHA-256)",
    );
    said(&A::Read(io_err()), "archive: no");
    said(&A::NoEndMark, "archive: it ends without an end mark");
    said(&A::CutOff(CutOff::Header), "archive: cut off in a header");
    said(
        &A::CutOff(CutOff::In("wyrmd".into())),
        "archive: cut off in wyrmd",
    );
    said(
        &A::CutOff(CutOff::After("wyrmd".into())),
        "archive: cut off after wyrmd",
    );
    said(&A::BadChecksum, "archive: bad header checksum");
    said(&A::NameNotUtf8(not_text()), "archive: a name is not UTF-8");
    for (refused, want) in [
        (
            Refused::Path,
            "archive: entry \"a/b\": a path, not a plain name",
        ),
        (Refused::HardLink, "archive: entry \"a/b\" is a hard link"),
        (
            Refused::SymbolicLink,
            "archive: entry \"a/b\" is a symbolic link",
        ),
        (
            Refused::Device,
            "archive: entry \"a/b\" is a device or a pipe",
        ),
        (Refused::Directory, "archive: entry \"a/b\" is a directory"),
        (
            Refused::Type('L'),
            "archive: entry \"a/b\" has type 'L': plain files only",
        ),
        (
            Refused::NotPlainName,
            "archive: entry \"a/b\": not a plain file name (no directories, no `..`)",
        ),
        (
            Refused::Reserved,
            "archive: entry a/b: the name of a file the broker writes",
        ),
        (Refused::Twice, "archive: entry a/b twice"),
    ] {
        said(
            &A::Entry {
                name: "a/b".into(),
                refused,
            },
            want,
        );
    }
    said(&A::TooManyFiles, "archive: more than 9 files");
    said(&A::BadSize, "archive: bad size");
    said(
        &A::EntryTooLarge {
            name: "big".into(),
            size: 1_048_577,
            max: MAX_EXTRA,
        },
        "archive: big has 1048577 bytes, more than 1048576",
    );
    said(
        &A::NotExecutable,
        "archive: wyrmd is not an executable file",
    );
    said(&A::DataAfterEnd, "archive: data after its end");
    said(&A::NoBinary, "archive: no wyrmd in it");
    said(&A::BinarySize(p()), "/p/f: 1 to 1073741824 bytes");
    said(
        &A::Extra("../x".into()),
        "../x: not a small file with a plain name",
    );

    let not_plain = || PlainFileError::NotPlain {
        path: p(),
        max: 4096,
    };
    said(&not_plain(), "/p/f: not a plain file of at most 4096 bytes");
    said(&PlainFileError::File(file()), "/p/f: no");
    let not_verified = |why: Unverified| LayoutError::NotVerified {
        version: v(),
        dir: PathBuf::from("/opt/versions/0.2.0"),
        why: Box::new(why),
    };
    for (why, want) in [
        (
            Unverified::File(not_plain()),
            "/p/f: not a plain file of at most 4096 bytes",
        ),
        (
            Unverified::SignatureNotText(not_text()),
            "signature: not text",
        ),
        (
            Unverified::Release(R::NotSigned),
            "signature: not made by a pinned release key",
        ),
        (
            Unverified::OtherVersion("0.3.0".into()),
            "its release document is of wyrmd 0.3.0",
        ),
        (
            Unverified::NoBuild,
            "its release has no build for this host",
        ),
        (
            Unverified::BinaryMismatch,
            "the binary is not the one its signed release names",
        ),
    ] {
        said(
            &not_verified(why),
            &format!("wyrmd 0.2.0 in /opt/versions/0.2.0 is not verified: {want}"),
        );
    }

    use LayoutError as L;
    said(
        &L::Version(BadVersion("x".into())),
        "version \"x\": not a version name",
    );
    said(&L::File(file()), "/p/f: no");
    said(
        &L::PlainFile(not_plain()),
        "/p/f: not a plain file of at most 4096 bytes",
    );
    said(&L::BinaryNotPlain(p()), "/p/f: not a plain file");
    said(&L::CurrentNotVersion(p()), "/p/f: not a link to a version");
    said(
        &L::Unsupported,
        "updates.mode \"self\" works on Linux and macOS only",
    );
    said(
        &L::NotInLayout {
            exe: p(),
            version: v(),
        },
        "updates.mode \"self\": this broker runs /p/f, not \
             <prefix>/versions/0.2.0/wyrmd (docs/operations.md §2 \"A broker that updates \
             itself\"; `wyrmd install-layout <prefix>` makes it)",
    );
    said(
        &L::CurrentNotLink {
            current: p(),
            version: v(),
        },
        "updates.mode \"self\": /p/f is not a symbolic link to versions/0.2.0 \
             (docs/operations.md §2 \"A broker that updates itself\")",
    );
    said(
        &L::NoGuard(p()),
        "updates.mode \"self\": no guard at /p/f \
             (docs/operations.md §2 \"A broker that updates itself\")",
    );
    said(&L::NoPrefix(p()), "/p/f: no prefix");
    said(
        &L::NotGuard(p()),
        "/p/f: the guard runs as <prefix>/bin/wyrmd-guard",
    );
    said(&L::NoSuchVersion(p()), "/p/f: no such version");
    said(
        &L::InstallUnsupported,
        "the layout of a self-updating broker needs Linux or macOS",
    );
    said(
        &L::OtherBinary {
            path: p(),
            version: v(),
        },
        "/p/f: another binary of version 0.2.0 is there",
    );
    said(&L::Encode(json()), &json_said);
    // issue 184: `bin/trusted.json` that is there and cannot be read
    let trusted_json = || TrustedError::Json {
        path: p(),
        source: json(),
    };
    said(
        &trusted_json(),
        &format!("/p/f: not a list of versions with the SHA-256 of each binary: {json_said}"),
    );
    said(
        &TrustedError::File(not_plain()),
        "/p/f: not a plain file of at most 4096 bytes",
    );
    said(
        &L::TrustedNotRead(TrustedError::File(not_plain())),
        "/p/f: not a plain file of at most 4096 bytes: it is not written again, it may \
             name other versions (docs/operations.md §2 \"A broker that updates itself\")",
    );
    said(
        &not_verified(Unverified::TrustedNotRead {
            trusted: TrustedError::File(not_plain()),
            release: Box::new(Unverified::NoBuild),
        }),
        "wyrmd 0.2.0 in /opt/versions/0.2.0 is not verified: its release has no build \
             for this host; and /p/f: not a plain file of at most 4096 bytes: no version put \
             there by hand is trusted",
    );
    said(
        &L::NothingVerified(Box::new(not_verified(Unverified::BinaryMismatch))),
        "wyrmd 0.2.0 in /opt/versions/0.2.0 is not verified: the binary is not the one \
             its signed release names. Nothing is started: a broker in updates.mode \"self\" \
             runs only a binary that a pinned release key signed or that `wyrmd \
             install-layout` put there",
    );

    use RestoreError as Rs;
    said(
        &Rs::Backup(wyrm_backup::backup::ReadError::File {
            path: p(),
            source: io_err(),
        }),
        "/p/f: no",
    );
    said(&Rs::NotBroker, "not a broker backup");
    said(&Rs::NotSealedForBroker, "not sealed for this broker");
    said(&Rs::SecretsKey(io_err()), "secrets.key: not readable");
    said(&Rs::SecretsKeyNotHex, "secrets.key: not readable");
    said(
        &Rs::Manifest(wyrm_backup::backup::KeyError::ManifestChanged),
        "its manifest is not this broker's: the manifest was changed after the backup was \
         made (its MAC does not match)",
    );
    said(&Rs::NoControl, "the backup has no control section");
    said(
        &Rs::UnknownStore("ledger".into()),
        "ledger: not a control-plane store",
    );
    said(
        &Rs::NotWalFile("control/state/a b".into()),
        "control/state/a b: not a file of a WAL store",
    );
    said(
        &Rs::StoreMissing("users".into()),
        "the backup does not hold the store users",
    );
    said(&Rs::File(file()), "/p/f: no");
    said(&RunError::File(file()), "/p/f: no");
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        said(
            &RunError::Failed {
                bin: p(),
                status: std::process::ExitStatus::from_raw(1 << 8),
                said: "refused".into(),
            },
            "/p/f (exit status: 1): refused",
        );
    }
    // a real `Elapsed`: it has no public constructor
    let elapsed = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(std::time::Duration::ZERO, std::future::pending::<()>()).await
        })
        .unwrap_err();
    said(
        &RunError::Timeout {
            bin: p(),
            secs: 10,
            source: elapsed,
        },
        "/p/f: no answer in 10 s",
    );
}

/// A document that is not text says so without its bytes: the cause is a
/// `Utf8Error`, whose `Debug` is two numbers, not the up to 1 MiB a
/// `FromUtf8Error` keeps (issue #180).
#[test]
fn a_document_that_is_not_text_is_not_quoted() {
    let mut doc = vec![b'a'; 1 << 20];
    doc[0] = 0xff;
    let e = bundle(&doc, "sig").unwrap_err();
    assert!(matches!(e, ReleaseError::IndexNotText(_)), "{e}");
    let debug = format!("{e:?}");
    assert!(debug.len() < 200, "{} bytes: {debug:.200}", debug.len());
}

/// The key of `secrets.key` is never in an error: not in its text, and
/// not in a cause a log could print.
#[test]
fn an_error_about_the_secrets_key_does_not_quote_it() {
    use std::error::Error as _;
    let e = RestoreError::SecretsKeyNotHex;
    assert!(e.source().is_none());
    assert_eq!(format!("{e:?}"), "SecretsKeyNotHex");
}

fn me() -> Identity {
    Identity {
        version: "0.1.0".into(),
        target: "x86_64-unknown-linux-musl".into(),
        schemas: BTreeMap::from([("registry".into(), 19), ("audit".into(), 1)]),
        replication: 1,
    }
}

fn release(version: &str) -> Release {
    Release {
        wyrmd_release: FORMAT,
        version: version.into(),
        date: "2026-11-13".into(),
        notes: String::new(),
        min_from: String::new(),
        schemas: me().schemas,
        replication: 1,
        targets: BTreeMap::from([(
            "x86_64-unknown-linux-musl".to_owned(),
            Asset {
                file: format!("wyrmd-{version}-x86_64-unknown-linux-musl.tar.gz"),
                sha256: "a".repeat(64),
                size: 10,
                url: String::new(),
                bin_sha256: "b".repeat(64),
            },
        )]),
    }
}

/// Put `bytes` in a file and name it as an asset whose binary is
/// `b"binary"`.
fn asset_of(dir: &Path, bytes: &[u8]) -> (PathBuf, Asset) {
    asset_with(dir, bytes, b"binary")
}

fn asset_with(dir: &Path, bytes: &[u8], bin: &[u8]) -> (PathBuf, Asset) {
    let path = dir.join("a.tar.gz");
    std::fs::write(&path, bytes).unwrap();
    let (sha256, size) = sha256_file(&path).unwrap();
    (
        path,
        Asset {
            file: "a.tar.gz".into(),
            sha256,
            size,
            url: String::new(),
            bin_sha256: wyrm_core::hex::sha256_hex(bin),
        },
    )
}

#[test]
fn a_release_is_read_only_under_a_pinned_key() {
    let bytes = serde_json::to_vec(&release("0.2.0")).unwrap();
    let sig = sign_release(&bytes, &key(1));
    let pinned = [key(1).verifying_key()];
    assert_eq!(
        read_release(&bytes, &sig, &pinned).unwrap().version,
        "0.2.0"
    );
    // another key signed it
    let err = read_release(&bytes, &sign_release(&bytes, &key(2)), &pinned).unwrap_err();
    assert!(matches!(err, ReleaseError::NotSigned), "{err}");
    // one byte changed after signing
    let mut changed = bytes.clone();
    let at = changed.iter().position(|b| *b == b'2').unwrap();
    changed[at] = b'9';
    assert!(matches!(
        read_release(&changed, &sig, &pinned),
        Err(ReleaseError::NotSigned)
    ));
    // a signature of the index domain does not sign a release
    let err = read_release(&bytes, &sign_index(&bytes, &key(1)), &pinned).unwrap_err();
    assert!(matches!(err, ReleaseError::NotSigned), "{err}");
    // no key pinned: nothing is trusted, whatever the document says
    let err = read_release(&bytes, &sig, &[]).unwrap_err();
    assert!(matches!(err, ReleaseError::NoPinnedKey), "{err}");
    // not a signature
    for none in ["zz", ""] {
        assert!(matches!(
            read_release(&bytes, none, &pinned),
            Err(ReleaseError::NoSignature)
        ));
    }
    // several lines: one good one is enough (a key being rotated)
    let two = format!("{}\n{sig}\n", sign_release(&bytes, &key(2)));
    assert!(read_release(&bytes, &two, &pinned).is_ok());
    // too large, before the signature is looked at
    let big = vec![b' '; MAX_RELEASE + 1];
    assert!(matches!(
        read_release(&big, &sig, &pinned),
        Err(ReleaseError::TooLarge {
            what: Document::Release,
            max: MAX_RELEASE
        })
    ));
}

/// The bytes of an index of `releases`, each signed by `signer`.
fn index_bytes(releases: &[Release], signer: &SigningKey) -> Vec<u8> {
    let file = IndexFile {
        wyrmd_releases: FORMAT,
        sequence: 7,
        created: "2026-11-13".into(),
        releases: releases
            .iter()
            .map(|r| {
                let doc = serde_json::to_string(r).unwrap();
                IndexEntry {
                    signature: sign_release(doc.as_bytes(), signer),
                    release: doc,
                }
            })
            .collect(),
    };
    serde_json::to_vec(&file).unwrap()
}

#[test]
fn an_index_names_the_latest_build_of_a_target() {
    let mut other = release("0.9.0");
    other.targets = BTreeMap::from([(
        "aarch64-linux".to_owned(),
        other.targets["x86_64-unknown-linux-musl"].clone(),
    )]);
    let all = [release("0.2.0"), release("0.10.0"), release("0.3.0"), other];
    let bytes = index_bytes(&all, &key(1));
    let pinned = [key(1).verifying_key()];
    let read = read_index(&bytes, &sign_index(&bytes, &key(1)), &pinned).unwrap();
    let version = |t: &str| read.latest(t).map(|s| s.release.version.clone());
    assert_eq!(
        version("x86_64-unknown-linux-musl").as_deref(),
        Some("0.10.0")
    );
    assert_eq!(version("aarch64-linux").as_deref(), Some("0.9.0"));
    assert!(read.latest("riscv64gc-unknown-linux-musl").is_none());
    // a signature of the release domain does not sign an index
    assert!(matches!(
        read_index(&bytes, &sign_release(&bytes, &key(1)), &pinned),
        Err(ReleaseError::NotSigned)
    ));
    // written again it is the same file
    assert_eq!(serde_json::to_vec(&read.to_file().unwrap()).unwrap(), bytes);
}

/// The index of a links release: signed over its SHA-256, its sequence and its date, by a
/// pinned key, as a document of its own.
#[test]
fn a_links_index_is_checked_with_its_signature() {
    let pinned = [key(1).verifying_key()];
    let index = b"[]";
    let file = sign_links_index(index, 7, "2026-12-28", "links-v2", &key(1)).unwrap();
    let said = check_links_index(index, &file, &pinned).unwrap();
    assert_eq!((said.sequence, said.created.as_str()), (7, "2026-12-28"));
    assert_eq!(said.tag, "links-v2");
    let e = check_links_index(b"[ ]", &file, &pinned).unwrap_err();
    assert!(matches!(e, ReleaseError::OtherLinksIndex), "{e}");
    let other = sign_links_index(index, 7, "", "", &key(2)).unwrap();
    // a statement that was changed, and one signed as a releases index
    let raised = String::from_utf8(file.clone())
        .unwrap()
        .replace(":7,", ":8,");
    assert_ne!(raised.as_bytes(), file);
    let mut kind: LinksSignature = serde_json::from_slice(&file).unwrap();
    kind.signature = sign_index(kind.statement.as_bytes(), &key(1));
    let kind = serde_json::to_vec(&kind).unwrap();
    for bad in [&other[..], raised.as_bytes(), &kind] {
        let e = check_links_index(index, bad, &pinned).unwrap_err();
        assert!(matches!(e, ReleaseError::NotSigned), "{e}");
    }
    let e = check_links_index(index, &file, &[]).unwrap_err();
    assert!(matches!(e, ReleaseError::NoPinnedKey), "{e}");
    let zero = sign_links_index(index, 0, "", "", &key(1)).unwrap();
    assert!(check_links_index(index, &zero, &pinned).is_err());
}

/// A signature of the list does not make its entries trusted: each
/// entry is a release document under its own signature.
#[test]
fn an_index_entry_is_trusted_only_by_its_own_signature() {
    let pinned = [key(1).verifying_key()];
    // the list is signed by the pinned key, one entry by another key:
    // what a signer does who signs an index it did not check
    let mut file: IndexFile =
        serde_json::from_slice(&index_bytes(&[release("0.2.0")], &key(1))).unwrap();
    let planted = serde_json::to_string(&release("9.9.9")).unwrap();
    file.releases.push(IndexEntry {
        signature: sign_release(planted.as_bytes(), &key(2)),
        release: planted.clone(),
    });
    let bytes = serde_json::to_vec(&file).unwrap();
    let err = read_index(&bytes, &sign_index(&bytes, &key(1)), &pinned).unwrap_err();
    let entry = |e: &ReleaseError, want: &dyn Fn(&ReleaseError) -> bool| matches!(e, ReleaseError::Entry(why) if want(why));
    assert!(
        entry(&err, &|why| matches!(why, ReleaseError::NotSigned)),
        "{err}"
    );
    // an entry without a signature, and one whose text was changed
    file.releases[1].signature = String::new();
    let bytes = serde_json::to_vec(&file).unwrap();
    let err = read_index(&bytes, &sign_index(&bytes, &key(1)), &pinned).unwrap_err();
    assert!(
        entry(&err, &|why| matches!(why, ReleaseError::NoSignature)),
        "{err}"
    );
    file.releases.pop();
    file.releases[0].release = file.releases[0].release.replace("0.2.0", "0.2.1");
    let bytes = serde_json::to_vec(&file).unwrap();
    let err = read_index(&bytes, &sign_index(&bytes, &key(1)), &pinned).unwrap_err();
    assert!(
        entry(&err, &|why| matches!(why, ReleaseError::NotSigned)),
        "{err}"
    );
    // the same version twice
    let bytes = index_bytes(&[release("0.2.0"), release("0.2.0")], &key(1));
    let err = read_index(&bytes, &sign_index(&bytes, &key(1)), &pinned).unwrap_err();
    assert!(
        matches!(&err, ReleaseError::Twice(v) if v == "0.2.0"),
        "{err}"
    );
    // adding a release needs that release's own signature
    let good = index_bytes(&[release("0.2.0")], &key(1));
    let index = read_index(&good, &sign_index(&good, &key(1)), &pinned).unwrap();
    let doc = serde_json::to_vec(&release("0.3.0")).unwrap();
    let err = index
        .clone()
        .with(&doc, &sign_release(&doc, &key(2)), &pinned, "")
        .unwrap_err();
    assert!(matches!(err, ReleaseError::NotSigned), "{err}");
    let more = index
        .with(&doc, &sign_release(&doc, &key(1)), &pinned, "2026-11-14")
        .unwrap();
    assert_eq!(more.releases.len(), 2);
    assert_eq!((more.sequence, more.created.as_str()), (8, "2026-11-14"));
    // a release of the same version replaces the entry
    let again = more
        .with(&doc, &sign_release(&doc, &key(1)), &pinned, "")
        .unwrap();
    assert_eq!(again.releases.len(), 2);
    assert_eq!(again.sequence, 9);
}

/// An index carries a sequence: a host refuses one older than it has
/// read, so an old, validly signed index that is put back hides nothing.
#[test]
fn an_older_index_than_one_read_is_refused() {
    let d = scratch("sequence");
    let pinned = [key(1).verifying_key()];
    let bytes = index_bytes(&[release("0.2.0")], &key(1));
    let sig = sign_index(&bytes, &key(1));
    // the channel file holds both; a changed index in it is refused
    let channel = bundle(&bytes, &sig).unwrap();
    let index = read_channel(&channel, &pinned).unwrap();
    assert_eq!(index.sequence, 7);
    let mut c: Channel = serde_json::from_slice(&channel).unwrap();
    c.index = c.index.replace("\"sequence\":7", "\"sequence\":9");
    assert!(matches!(
        read_channel(&serde_json::to_vec(&c).unwrap(), &pinned),
        Err(ReleaseError::NotSigned)
    ));
    assert!(matches!(
        read_channel(b"{}", &pinned),
        Err(ReleaseError::Json {
            what: Document::Channel,
            ..
        })
    ));
    // an index without a sequence is none
    let mut file: IndexFile = serde_json::from_slice(&bytes).unwrap();
    file.sequence = 0;
    let zero = serde_json::to_vec(&file).unwrap();
    assert!(matches!(
        read_index(&zero, &sign_index(&zero, &key(1)), &pinned),
        Err(ReleaseError::IndexHeader)
    ));
    // what a host has read
    assert_eq!(seen_sequence(&d).unwrap(), 0);
    note_sequence(&d, 7).unwrap();
    note_sequence(&d, 7).unwrap();
    note_sequence(&d, 9).unwrap();
    assert_eq!(seen_sequence(&d).unwrap(), 9);
    let err = note_sequence(&d, 8).unwrap_err();
    assert!(
        matches!(
            err,
            ReleaseError::SequenceWentBack {
                sequence: 8,
                seen: 9
            }
        ),
        "{err}"
    );
    assert_eq!(seen_sequence(&d).unwrap(), 9);
    // what another host of the site has read raises it, and never lowers it
    raise_seen(&d, 4).unwrap();
    assert_eq!(seen_sequence(&d).unwrap(), 9);
    raise_seen(&d, 12).unwrap();
    assert_eq!(seen_sequence(&d).unwrap(), 12);
    let _ = std::fs::remove_dir_all(&d);
}

/// The links index has a sequence of its own (`links.seen`): the highest one read stays, and
/// another host's raises it and never lowers it.
#[test]
fn the_links_sequence_is_raised_and_never_lowered() {
    let d = scratch("links-seen");
    assert_eq!(links_seen(&d).unwrap(), 0);
    note_links(&d, 9).unwrap();
    note_links(&d, 9).unwrap();
    let e = note_links(&d, 8).unwrap_err();
    assert!(matches!(
        e,
        ReleaseError::LinksWentBack {
            sequence: 8,
            seen: 9
        }
    ));
    raise_links_seen(&d, 4).unwrap();
    assert_eq!(links_seen(&d).unwrap(), 9);
    raise_links_seen(&d, 12).unwrap();
    assert_eq!(links_seen(&d).unwrap(), 12);
    assert_eq!(seen_sequence(&d).unwrap(), 0, "a number of its own");
    std::fs::write(d.join(LINKS_SEEN_FILE), "x").unwrap();
    let e = note_links(&d, 20).unwrap_err();
    assert!(e.to_string().contains(LINKS_SEEN_FILE), "{e}");
}

/// `update.seen` that is there and cannot be told refuses every index
/// (issue 184): only a host that has no file starts at 0.
#[test]
fn a_damaged_seen_file_refuses_the_index() {
    let d = scratch("seen-damaged");
    let path = d.join(SEEN_FILE);
    // no file: a fresh host
    note_sequence(&d, 3).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "3");
    // a file as this broker wrote it, and one an operator wrote by hand
    note_sequence(&d, 3).unwrap();
    std::fs::write(&path, "5\n").unwrap();
    note_sequence(&d, 5).unwrap();
    assert!(note_sequence(&d, 4).is_err());
    for (case, bytes) in [
        ("empty", &b""[..]),
        ("not a number", b"nine"),
        ("negative", b"-1"),
        ("over u64", b"18446744073709551616"),
        ("not text", &[0xff, 0xfe]),
        ("oversized", &[b'1'; 4096]),
    ] {
        std::fs::write(&path, bytes).unwrap();
        // a lower sequence, the same and a higher one: none is taken
        for sequence in [1, 5, 1 << 40] {
            let err = note_sequence(&d, sequence).unwrap_err();
            let typed = match case {
                "empty" | "not a number" | "negative" | "over u64" => {
                    matches!(err, ReleaseError::SeenNotNumber { .. })
                }
                "not text" => matches!(err, ReleaseError::SeenNotText { .. }),
                _ => matches!(
                    err,
                    ReleaseError::SeenNotRead(PlainFileError::NotPlain { max: 32, .. })
                ),
            };
            assert!(typed, "{case}: {sequence}: {err:?}");
            // the refusal names the file
            assert!(err.to_string().contains(SEEN_FILE), "{case}: {err}");
        }
        assert!(seen_sequence(&d).is_err(), "{case}");
        // and the file is not written over
        assert_eq!(std::fs::read(&path).unwrap(), bytes, "{case}");
    }
    // not a plain file
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    for sequence in [1, 9] {
        let err = note_sequence(&d, sequence).unwrap_err();
        assert!(
            matches!(
                err,
                ReleaseError::SeenNotRead(PlainFileError::NotPlain { .. })
            ),
            "{err:?}"
        );
    }
    std::fs::remove_dir(&path).unwrap();
    #[cfg(unix)]
    {
        // a link, also one to a good file
        std::fs::write(d.join("other"), "2").unwrap();
        std::os::unix::fs::symlink(d.join("other"), &path).unwrap();
        for sequence in [1, 9] {
            let err = note_sequence(&d, sequence).unwrap_err();
            assert!(
                matches!(
                    err,
                    ReleaseError::SeenNotRead(PlainFileError::NotPlain { .. })
                ),
                "{err:?}"
            );
        }
        assert_eq!(std::fs::read_to_string(d.join("other")).unwrap(), "2");
        std::fs::remove_file(&path).unwrap();
    }
    // the operator removed the file: the guard starts again, once
    note_sequence(&d, 1).unwrap();
    assert!(matches!(
        note_sequence(&d, 0),
        Err(ReleaseError::SequenceWentBack {
            sequence: 0,
            seen: 1
        })
    ));
    let _ = std::fs::remove_dir_all(&d);
}

/// `update.seen` that this user may not read refuses every index.
#[cfg(unix)]
#[test]
fn an_unreadable_seen_file_refuses_the_index() {
    use std::os::unix::fs::PermissionsExt;
    let d = scratch("seen-unreadable");
    let path = d.join(SEEN_FILE);
    std::fs::write(&path, "9").unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&path).is_ok() {
        // root reads every file: the case cannot be made
        let _ = std::fs::remove_dir_all(&d);
        return;
    }
    for sequence in [8, 9, 10] {
        let err = note_sequence(&d, sequence).unwrap_err();
        assert!(
            matches!(
                err,
                ReleaseError::SeenNotRead(PlainFileError::File(ref f))
                    if f.path == path
                        && f.source.kind() == std::io::ErrorKind::PermissionDenied
            ),
            "{sequence}: {err:?}"
        );
    }
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "9");
    assert!(matches!(
        note_sequence(&d, 8),
        Err(ReleaseError::SequenceWentBack { .. })
    ));
    note_sequence(&d, 10).unwrap();
    assert_eq!(seen_sequence(&d).unwrap(), 10);
    let _ = std::fs::remove_dir_all(&d);
}

/// `install-layout` takes the packages of the broker's own apps along, and installs nothing
/// when one is not beside the binary.
#[cfg(unix)]
#[test]
fn the_layout_takes_the_app_packages_along() {
    let d = scratch("layout-apps");
    let exe = d.join("wyrmd");
    std::fs::write(&exe, b"v1").unwrap();
    std::fs::write(d.join("alarm.zip"), b"a").unwrap();
    let opt = d.join("opt");
    let apps = ["alarm", "dql"];
    let e = Layout::install(&opt, &exe, "0.1.0", &apps).unwrap_err();
    assert!(
        matches!(&e, LayoutError::AppPackages(f) if f.len() == 1 && f[0].ends_with("dql.zip")),
        "{e}"
    );
    assert!(!opt.join("versions/0.1.0").exists() && !opt.join("current").exists());
    std::fs::write(d.join("dql.zip"), b"d").unwrap();
    let l = Layout::install(&opt, &exe, "0.1.0", &apps).unwrap();
    for (f, is) in [("alarm.zip", b"a"), ("dql.zip", b"d")] {
        assert_eq!(std::fs::read(l.current().join(f)).unwrap(), is);
    }
    // what a copy that was cut off left is replaced
    std::fs::write(l.current().join("dql.zip"), b"").unwrap();
    std::fs::write(l.current().join("alarm.zip.part"), b"x").unwrap();
    std::fs::remove_file(l.current().join("alarm.zip")).unwrap();
    Layout::install(&opt, &exe, "0.1.0", &apps).unwrap();
    for (f, is) in [("alarm.zip", b"a"), ("dql.zip", b"d")] {
        assert_eq!(std::fs::read(l.current().join(f)).unwrap(), is);
    }
    assert!(!l.current().join("alarm.zip.part").exists());
    // again from its own place: nothing is missing
    Layout::install(&opt, &l.bin_of("0.1.0"), "0.1.0", &apps).unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

/// `bin/trusted.json` that cannot be read is not written again without
/// the versions it named (issue 184), and trusts nothing meanwhile.
#[cfg(unix)]
#[test]
fn a_damaged_trusted_list_is_not_written_over() {
    let d = scratch("trusted-damaged");
    let exe = d.join("built");
    std::fs::write(&exe, b"v1").unwrap();
    let l = Layout::install(&d.join("opt"), &exe, "0.1.0", &[]).unwrap();
    let pinned = [key(1).verifying_key()];
    l.verify("0.1.0", &pinned).unwrap();
    let good = std::fs::read(l.trusted()).unwrap();
    let next = d.join("next");
    std::fs::write(&next, b"v2").unwrap();
    for (case, bytes) in [
        ("cut off", &good[..good.len() / 2]),
        ("empty", &b""[..]),
        ("another document", b"[1, 2]"),
    ] {
        std::fs::write(l.trusted(), bytes).unwrap();
        // nothing is trusted by it
        let err = l.verify("0.1.0", &pinned).unwrap_err();
        assert!(
            matches!(
                unverified(&err),
                Some(Unverified::TrustedNotRead {
                    trusted: TrustedError::Json { .. },
                    ..
                })
            ),
            "{case}: {err:?}"
        );
        assert!(err.to_string().contains(TRUSTED), "{case}: {err}");
        // and a version put there by hand does not replace it
        let err = Layout::install(&l.prefix, &next, "0.2.0", &[]).unwrap_err();
        assert!(
            matches!(err, LayoutError::TrustedNotRead(TrustedError::Json { .. })),
            "{case}: {err:?}"
        );
        assert_eq!(std::fs::read(l.trusted()).unwrap(), bytes, "{case}");
        assert!(!l.bin_of("0.2.0").exists(), "{case}: nothing is copied");
    }
    // not a plain file
    std::fs::remove_file(l.trusted()).unwrap();
    std::fs::write(d.join("other.json"), &good).unwrap();
    std::os::unix::fs::symlink(d.join("other.json"), l.trusted()).unwrap();
    assert!(l.verify("0.1.0", &pinned).is_err());
    assert!(matches!(
        Layout::install(&l.prefix, &next, "0.2.0", &[]),
        Err(LayoutError::TrustedNotRead(TrustedError::File(
            PlainFileError::NotPlain { .. }
        )))
    ));
    assert_eq!(std::fs::read(d.join("other.json")).unwrap(), good);
    std::fs::remove_file(l.trusted()).unwrap();
    // the file put back: the old entry is kept beside the new one
    std::fs::write(l.trusted(), &good).unwrap();
    Layout::install(&l.prefix, &next, "0.2.0", &[]).unwrap();
    l.verify("0.1.0", &pinned).unwrap();
    l.verify("0.2.0", &pinned).unwrap();
    // no file: an empty list, as on a new prefix
    std::fs::remove_file(l.trusted()).unwrap();
    assert!(l.verify("0.1.0", &pinned).is_err());
    Layout::install(&l.prefix, &next, "0.2.0", &[]).unwrap();
    l.verify("0.2.0", &pinned).unwrap();
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn release_documents_are_bounded() {
    let bad = |f: &dyn Fn(&mut Release)| {
        let mut r = release("0.2.0");
        f(&mut r);
        r.check().unwrap_err()
    };
    assert!(matches!(
        bad(&|r| r.wyrmd_release = 2),
        ReleaseError::Format {
            what: Document::Release,
            found: 2
        }
    ));
    for name in ["../0.2.0", "0.2/x"] {
        assert!(matches!(
            bad(&|r| r.version = name.into()),
            ReleaseError::Version(_)
        ));
    }
    assert!(matches!(
        bad(&|r| r.version = "1x".into()),
        ReleaseError::NotDotted(_)
    ));
    assert!(matches!(
        bad(&|r| r.notes = "http://x".into()),
        ReleaseError::NotesUrl
    ));
    assert!(matches!(bad(&|r| r.targets.clear()), ReleaseError::Targets));
    let t = "x86_64-unknown-linux-musl";
    let asset = |f: &dyn Fn(&mut Asset)| match bad(&|r| f(r.targets.get_mut(t).unwrap())) {
        ReleaseError::Asset { target, fault } if target == t => fault,
        other => panic!("{other}"),
    };
    assert!(matches!(
        asset(&|a| a.file = "../x.tar.gz".into()),
        AssetFault::File(_)
    ));
    assert!(matches!(
        asset(&|a| a.file = "x.zip".into()),
        AssetFault::File(_)
    ));
    assert_eq!(asset(&|a| a.sha256 = "A".repeat(64)), AssetFault::Sha256);
    assert_eq!(
        asset(&|a| a.size = MAX_ARCHIVE + 1),
        AssetFault::Size(MAX_ARCHIVE + 1)
    );
    assert_eq!(asset(&|a| a.size = 0), AssetFault::Size(0));
    assert_eq!(
        asset(&|a| a.url = "http://h/x.tar.gz".into()),
        AssetFault::Url
    );
}

#[test]
fn a_linux_target_has_a_twin_of_the_other_c_library() {
    for (a, b) in [
        ("aarch64-unknown-linux-musl", "aarch64-unknown-linux-gnu"),
        ("x86_64-unknown-linux-musl", "x86_64-unknown-linux-gnu"),
        (
            "armv7-unknown-linux-musleabihf",
            "armv7-unknown-linux-gnueabihf",
        ),
        (
            "arm-unknown-linux-musleabihf",
            "arm-unknown-linux-gnueabihf",
        ),
    ] {
        assert_eq!(libc_twin(a).as_deref(), Some(b));
        assert_eq!(libc_twin(b).as_deref(), Some(a));
        assert!(same_host(a, b) && same_host(b, a) && same_host(a, a));
    }
    for none in [
        "aarch64-apple-darwin",
        "x86_64-pc-windows-gnu",
        "aarch64-linux-android",
        "aarch64-unknown-linux-ohos",
        "aarch64-unknown-linux",
        "a-b-linux-gnu-x",
    ] {
        assert_eq!(libc_twin(none), None, "{none}");
    }
    assert!(!same_host(
        "aarch64-unknown-linux-gnu",
        "x86_64-unknown-linux-musl"
    ));
    // the exact build first, the twin only when there is none
    let mut r = release("0.2.0");
    let musl = r.targets["x86_64-unknown-linux-musl"].clone();
    let gnu = Asset {
        file: "wyrmd-0.2.0-x86_64-unknown-linux-gnu.tar.gz".into(),
        ..musl.clone()
    };
    r.targets
        .insert("x86_64-unknown-linux-gnu".into(), gnu.clone());
    assert_eq!(r.asset_for("x86_64-unknown-linux-gnu"), Some(&gnu));
    assert_eq!(r.asset_for("x86_64-unknown-linux-musl"), Some(&musl));
    r.targets.remove("x86_64-unknown-linux-musl");
    assert_eq!(r.asset_for("x86_64-unknown-linux-musl"), Some(&gnu));
    assert_eq!(r.asset_for("aarch64-unknown-linux-musl"), None);
}

#[test]
fn an_update_never_goes_down_and_never_below_the_schema() {
    let me = me();
    assert!(release("0.2.0").compatible(&me).is_ok());
    // the same and an older version
    // (and a pre-release of what runs is older)
    for old in ["0.1.0", "0.0.9", "0.1.0-rc1"] {
        let err = release(old).compatible(&me).unwrap_err();
        assert!(matches!(err, Incompatible::NotNewer { .. }), "{err}");
    }
    // a host of the other C library takes the static build of its architecture
    // (ADR 0055); the release() archives are of x86_64-unknown-linux-musl
    let mut gnu = me.clone();
    gnu.target = "x86_64-unknown-linux-gnu".into();
    assert!(release("0.2.0").compatible(&gnu).is_ok());
    // no build for this host
    let mut arm = me.clone();
    arm.target = "aarch64-linux".into();
    assert!(matches!(
        release("0.2.0").compatible(&arm),
        Err(Incompatible::NoBuild { .. })
    ));
    // too old to start from
    let mut r = release("0.5.0");
    r.min_from = "0.3.0".into();
    let err = r.compatible(&me).unwrap_err();
    assert!(
        matches!(&err, Incompatible::TooOld { min_from, .. } if min_from == "0.3.0"),
        "{err}"
    );
    r.min_from = "0.1.0".into();
    assert!(r.compatible(&me).is_ok());
    // a newer version that writes an older SCHEMA
    let mut r = release("0.2.0");
    r.schemas.insert("registry".into(), 18);
    let err = r.compatible(&me).unwrap_err();
    assert!(
        matches!(
            &err,
            Incompatible::OlderSchema { store, writes: 18, have: 19, .. } if store == "registry"
        ),
        "{err}"
    );
    // or does not say
    let mut r = release("0.2.0");
    r.schemas.remove("audit");
    assert!(matches!(
        r.compatible(&me),
        Err(Incompatible::SchemaNotNamed { store, .. }) if store == "audit"
    ));
    // a store this version cannot put back after a failed update
    let mut r = release("0.2.0");
    r.schemas.insert("ledger".into(), 1);
    let err = r.compatible(&me).unwrap_err();
    assert!(
        matches!(&err, Incompatible::UnknownStore { store, .. } if store == "ledger"),
        "{err}"
    );
    let mut odd = me.clone();
    odd.schemas.insert("ledger".into(), 1);
    assert!(matches!(
        r.compatible(&odd),
        Err(Incompatible::UnknownStore { .. })
    ));
    // a SCHEMA that moves up is fine and is named
    let mut r = release("0.2.0");
    r.schemas.insert("registry".into(), 20);
    assert!(r.compatible(&me).is_ok());
    assert_eq!(r.moves(&me), ["registry"]);
    assert!(release("0.2.0").moves(&me).is_empty());
}

#[test]
fn versions_compare_as_numbers() {
    assert!(newer("0.10.0", "0.9.2"));
    assert!(!newer("0.9.2", "0.10.0"));
    assert!(newer("1.0.0", "1.0.0-rc1"));
    assert!(!newer("1.0.0-rc1", "1.0.0"));
    assert!(!newer("1.0.0+b2", "1.0.0+b1"));
    assert!(!newer("abc", "0.1.0"), "not dotted numbers: never newer");
    assert!(check_version("0.2.0-rc1+b3").is_ok());
    for bad in ["", ".", "..", "a", "0/1", "0..1", "0 1", "-1"] {
        assert!(check_version(bad).is_err(), "{bad:?}");
    }
}

#[test]
fn an_archive_is_unpacked_into_a_new_version_directory() {
    let d = scratch("unpack");
    let gz = tar_gz(&[
        tar_entry("./wyrmd", b'0', 0o700, b"#!/bin/sh\nexit 0\n"),
        tar_entry("LICENSE", b'0', 0o777, b"Apache-2.0"),
    ]);
    let (path, asset) = asset_with(&d, &gz, b"#!/bin/sh\nexit 0\n");
    let versions = d.join("versions");
    let bin = unpack(&path, &asset, &versions, "0.2.0").unwrap();
    assert_eq!(bin, versions.join("0.2.0").join("wyrmd"));
    assert_eq!(std::fs::read(&bin).unwrap(), b"#!/bin/sh\nexit 0\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o7777;
        // the broker's modes, not the archive's
        assert_eq!(mode(&bin) & 0o777 & !0o022, 0o755);
        assert_eq!(mode(&versions.join("0.2.0").join("LICENSE")) & 0o111, 0);
    }
    assert!(!versions.join(".0.2.0.part").exists());
    // again: the directory is replaced
    assert!(unpack(&path, &asset, &versions, "0.2.0").is_ok());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_hostile_archive_is_refused_and_leaves_nothing() {
    let d = scratch("hostile");
    let versions = d.join("versions");
    let good = tar_entry("wyrmd", b'0', 0o755, b"binary");
    let refuse = |name: &str, entries: &[Vec<u8>], want: &dyn Fn(&ArchiveError) -> bool| {
        let (path, asset) = asset_of(&d, &tar_gz(entries));
        let err = unpack(&path, &asset, &versions, "0.2.0").unwrap_err();
        assert!(want(&err), "{name}: {err}");
        assert!(
            !versions.join("0.2.0").exists(),
            "{name}: a version is there"
        );
        assert!(
            !versions.join(".0.2.0.part").exists(),
            "{name}: a part is left"
        );
    };
    refuse(
        "traversal",
        &[good.clone(), tar_entry("../evil", b'0', 0o644, b"x")],
        &entry(Refused::NotPlainName),
    );
    refuse(
        "absolute",
        &[good.clone(), tar_entry("/etc/cron.d/x", b'0', 0o644, b"x")],
        &entry(Refused::NotPlainName),
    );
    refuse(
        "nested",
        &[good.clone(), tar_entry("a/b", b'0', 0o644, b"x")],
        &entry(Refused::NotPlainName),
    );
    refuse(
        "hidden",
        &[good.clone(), tar_entry(".profile", b'0', 0o644, b"x")],
        &entry(Refused::NotPlainName),
    );
    refuse(
        "symlink",
        &[good.clone(), tar_entry("link", b'2', 0o777, b"")],
        &entry(Refused::SymbolicLink),
    );
    refuse(
        "symlink as the binary",
        &[tar_entry("wyrmd", b'2', 0o777, b"")],
        &entry(Refused::SymbolicLink),
    );
    refuse(
        "hard link",
        &[good.clone(), tar_entry("hard", b'1', 0o644, b"")],
        &entry(Refused::HardLink),
    );
    refuse(
        "device",
        &[good.clone(), tar_entry("null", b'3', 0o644, b"")],
        &entry(Refused::Device),
    );
    refuse(
        "fifo",
        &[good.clone(), tar_entry("pipe", b'6', 0o644, b"")],
        &entry(Refused::Device),
    );
    refuse(
        "directory",
        &[tar_entry("dir/", b'5', 0o755, b""), good.clone()],
        &entry(Refused::Directory),
    );
    refuse(
        "long name header",
        &[tar_entry("././@LongLink", b'L', 0o644, b"x"), good.clone()],
        &entry(Refused::Type('L')),
    );
    refuse(
        "twice",
        &[good.clone(), good.clone()],
        &entry(Refused::Twice),
    );
    refuse(
        "no binary",
        &[tar_entry("README", b'0', 0o644, b"x")],
        &|e| matches!(e, ArchiveError::NoBinary),
    );
    refuse(
        "not executable",
        &[tar_entry("wyrmd", b'0', 0o644, b"binary")],
        &|e| matches!(e, ArchiveError::NotExecutable),
    );
    refuse(
        "oversized extra",
        &[
            good.clone(),
            tar_entry("big", b'0', 0o644, &vec![0u8; MAX_EXTRA as usize + 1]),
        ],
        &|e| matches!(e, ArchiveError::EntryTooLarge { name, max: MAX_EXTRA, .. } if name == "big"),
    );
    let many: Vec<Vec<u8>> = std::iter::once(good.clone())
        .chain((0..MAX_FILES).map(|i| tar_entry(&format!("f{i}"), b'0', 0o644, b"x")))
        .collect();
    refuse("too many", &many, &|e| {
        matches!(e, ArchiveError::TooManyFiles)
    });
    // a header that claims more than is there
    let mut cut = tar_entry("wyrmd", b'0', 0o755, b"binary");
    cut.truncate(512 + 3);
    let (path, asset) = asset_of(&d, &{
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&cut).unwrap();
        gz.finish().unwrap()
    });
    assert!(matches!(
        unpack(&path, &asset, &versions, "0.2.0"),
        Err(ArchiveError::CutOff(CutOff::In(name))) if name == "wyrmd"
    ));
    // a header with a broken checksum
    let mut broken = good.clone();
    broken[0] = b'x';
    refuse("checksum", &[broken], &|e| {
        matches!(e, ArchiveError::BadChecksum)
    });
    // data after the end
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&[good.clone(), vec![0u8; 1024], b"#!/bin/sh".to_vec()].concat())
        .unwrap();
    let tail = gz.finish().unwrap();
    let (path, asset) = asset_of(&d, &tail);
    assert!(matches!(
        unpack(&path, &asset, &versions, "0.2.0"),
        Err(ArchiveError::DataAfterEnd)
    ));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_hash_and_the_size_are_checked_before_the_unpack() {
    let d = scratch("hash");
    let versions = d.join("versions");
    let gz = tar_gz(&[tar_entry("wyrmd", b'0', 0o755, b"binary")]);
    let (path, asset) = asset_of(&d, &gz);
    let mut wrong = asset.clone();
    wrong.sha256 = "0".repeat(64);
    let err = unpack(&path, &wrong, &versions, "0.2.0").unwrap_err();
    assert!(matches!(err, ArchiveError::HashMismatch), "{err}");
    let mut wrong = asset.clone();
    wrong.size += 1;
    let err = unpack(&path, &wrong, &versions, "0.2.0").unwrap_err();
    assert!(
        matches!(err, ArchiveError::SizeMismatch { size, want } if want == size + 1),
        "{err}"
    );
    // nothing was made: not even the part directory
    assert!(!versions.join(".0.2.0.part").exists());
    assert!(!versions.join("0.2.0").exists());
    // a version name that is a path
    assert!(matches!(
        unpack(&path, &asset, &versions, "../0.2.0"),
        Err(ArchiveError::Version(_))
    ));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_packed_archive_unpacks_to_the_same_binary() {
    let d = scratch("pack");
    let bin = d.join("built");
    let bytes: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(&bin, &bytes).unwrap();
    let out = d.join("wyrmd-0.2.0-x86_64-unknown-linux-musl.tar.gz");
    let level = flate2::Compression::default();
    let asset = pack(&bin, &[("LICENSE", b"Apache-2.0")], &out, level).unwrap();
    assert_eq!(asset.file, "wyrmd-0.2.0-x86_64-unknown-linux-musl.tar.gz");
    // the same input gives the same archive (no time, no owner in it)
    let again = pack(
        &bin,
        &[("LICENSE", b"Apache-2.0")],
        &d.join("again.tar.gz"),
        level,
    )
    .unwrap();
    assert_eq!(again.sha256, asset.sha256);
    let unpacked = unpack(&out, &asset, &d.join("versions"), "0.2.0").unwrap();
    assert_eq!(std::fs::read(unpacked).unwrap(), bytes);
    for extra in ["../x", "wyrmd"] {
        assert!(matches!(
            pack(&bin, &[(extra, b"")], &out, level),
            Err(ArchiveError::Extra(name)) if name == extra
        ));
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(unix)]
#[test]
fn the_layout_is_checked_and_switched_by_one_rename() {
    let d = scratch("layout");
    let exe = d.join("built");
    std::fs::write(&exe, b"v1").unwrap();
    // a binary that sits anywhere else is refused, and the reason says so
    let err = Layout::of_broker(&exe, "0.1.0").unwrap_err();
    assert!(matches!(err, LayoutError::NotInLayout { .. }), "{err}");
    let l = Layout::install(&d.join("opt"), &exe, "0.1.0", &[]).unwrap();
    assert_eq!(l.current_version().as_deref(), Some("0.1.0"));
    assert_eq!(std::fs::read(l.guard()).unwrap(), b"v1");
    assert_eq!(Layout::of_broker(&l.bin_of("0.1.0"), "0.1.0").unwrap(), l);
    // through the link too
    assert_eq!(
        Layout::of_broker(&l.current().join(BIN), "0.1.0").unwrap(),
        l
    );
    assert_eq!(Layout::of_guard(&l.guard()).unwrap(), l);
    // the binary says another version than its directory
    assert!(matches!(
        Layout::of_broker(&l.bin_of("0.1.0"), "0.2.0"),
        Err(LayoutError::NotInLayout { .. })
    ));
    // without the guard
    let guard = l.guard();
    std::fs::rename(&guard, d.join("guard.away")).unwrap();
    let err = Layout::of_broker(&l.bin_of("0.1.0"), "0.1.0").unwrap_err();
    assert!(matches!(err, LayoutError::NoGuard(_)), "{err}");
    std::fs::rename(d.join("guard.away"), &guard).unwrap();
    // a version that is not there cannot become current
    assert!(matches!(
        l.switch("0.2.0"),
        Err(LayoutError::NoSuchVersion(_))
    ));
    std::fs::create_dir_all(l.versions().join("0.2.0")).unwrap();
    std::fs::write(l.bin_of("0.2.0"), b"v2").unwrap();
    l.switch("0.2.0").unwrap();
    assert_eq!(l.current_version().as_deref(), Some("0.2.0"));
    assert_eq!(std::fs::read(l.current().join(BIN)).unwrap(), b"v2");
    assert!(!d.join("opt").join(".current.new").exists());
    // `current` as a directory is not the layout
    let err = Layout::of_broker(&l.bin_of("0.1.0"), "0.1.0").unwrap_err();
    assert!(matches!(err, LayoutError::CurrentNotLink { .. }), "{err}");
    // the guard follows a confirmed version
    assert!(!l.guard_is(&l.bin_of("0.2.0")));
    l.refresh_guard(&l.bin_of("0.2.0")).unwrap();
    assert!(l.guard_is(&l.bin_of("0.2.0")));
    // old versions go, the kept ones stay
    std::fs::create_dir_all(l.versions().join(".0.3.0.part")).unwrap();
    assert_eq!(l.prune(&["0.2.0"]), ["0.1.0"]);
    assert!(l.bin_of("0.2.0").is_file());
    assert!(!l.versions().join(".0.3.0.part").exists());
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(unix)]
#[test]
fn the_guard_takes_a_failed_trial_back() {
    let d = scratch("guard");
    let exe = d.join("built");
    std::fs::write(&exe, b"v1").unwrap();
    let l = Layout::install(&d.join("opt"), &exe, "0.1.0", &[]).unwrap();
    std::fs::create_dir_all(l.versions().join("0.2.0")).unwrap();
    std::fs::write(l.bin_of("0.2.0"), b"v2").unwrap();
    let data = d.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let run = || guard(&l, &data, "0.1.0", None).unwrap();
    // nothing to do without an update
    assert_eq!(run(), Guarded::Nothing);
    assert!(guard_stamp(&data).is_some_and(|t| t + 5 >= now_s()));
    let trial = |f: &dyn Fn(&mut UpdateFile)| {
        l.switch("0.2.0").unwrap();
        let mut u = UpdateFile {
            from: "0.1.0".into(),
            to: "0.2.0".into(),
            state: UpdateState::Trial,
            trial_s: 180,
            ..Default::default()
        };
        f(&mut u);
        u.save(&data).unwrap();
    };
    // a trial that goes on is left alone, and its starts are counted:
    // the new version gets three, also when it cannot even start
    trial(&|_| {});
    for n in 1..=MAX_ATTEMPTS {
        assert_eq!(run(), Guarded::Nothing);
        assert_eq!(UpdateFile::load(&data).unwrap().attempts, n);
        assert_eq!(l.current_version().as_deref(), Some("0.2.0"));
    }
    assert!(matches!(run(), Guarded::RolledBack { .. }));
    assert_eq!(l.current_version().as_deref(), Some("0.1.0"));
    // the two reasons
    for (name, f) in [
        (
            "attempts",
            (&|u: &mut UpdateFile| u.attempts = 3) as &dyn Fn(&mut UpdateFile),
        ),
        ("gave up", &|u: &mut UpdateFile| {
            u.failed = "link plc1 is not back".into()
        }),
    ] {
        trial(f);
        let r = run();
        assert!(
            matches!(&r, Guarded::RolledBack { from, restored: false, .. } if from == "0.1.0"),
            "{name}: {r:?}"
        );
        assert_eq!(l.current_version().as_deref(), Some("0.1.0"), "{name}");
        let u = UpdateFile::load(&data).unwrap();
        assert_eq!(u.state, UpdateState::RolledBack, "{name}");
        assert!(!u.reason.is_empty() && !u.audited, "{name}");
    }
    // a confirmed update is rolled back only when asked
    trial(&|u| u.state = UpdateState::Confirmed);
    assert_eq!(run(), Guarded::Nothing);
    assert_eq!(l.current_version().as_deref(), Some("0.2.0"));
    trial(&|u| {
        u.state = UpdateState::Confirmed;
        u.rollback = "user:ann".into();
    });
    assert!(matches!(run(), Guarded::RolledBack { .. }));
    assert_eq!(
        UpdateFile::load(&data).unwrap().reason,
        "rolled back by user:ann"
    );
    // by hand, with the text of docs/operations.md ("A rollback by hand")
    trial(&|u| u.state = UpdateState::Confirmed);
    let file = data.join(STATE_FILE);
    let text = std::fs::read_to_string(&file).unwrap();
    let asked = text.replace(r#""rollback": """#, r#""rollback": "by hand""#);
    assert_ne!(asked, text);
    std::fs::write(&file, asked).unwrap();
    assert!(matches!(run(), Guarded::RolledBack { .. }));
    assert_eq!(l.current_version().as_deref(), Some("0.1.0"));
    // the old version is gone: the new one stays, and that is said
    trial(&|u| u.attempts = 3);
    std::fs::rename(l.versions().join("0.1.0"), d.join("away")).unwrap();
    assert!(matches!(run(), Guarded::Stuck(_)));
    assert_eq!(l.current_version().as_deref(), Some("0.2.0"));
    let u = UpdateFile::load(&data).unwrap();
    assert_eq!(u.state, UpdateState::Failed);
    assert!(u.reason.contains("wyrmd 0.2.0 stays"), "{}", u.reason);
    let _ = std::fs::remove_dir_all(&d);
}

/// The clock decides nothing in a trial: a host that was off for longer
/// than the trial comes back into the trial it left.
#[cfg(unix)]
#[test]
fn downtime_is_not_a_failed_trial() {
    let d = scratch("guard-clock");
    let exe = d.join("built");
    std::fs::write(&exe, b"v1").unwrap();
    let l = Layout::install(&d.join("opt"), &exe, "0.1.0", &[]).unwrap();
    std::fs::create_dir_all(l.versions().join("0.2.0")).unwrap();
    std::fs::write(l.bin_of("0.2.0"), b"v2").unwrap();
    l.switch("0.2.0").unwrap();
    let data = d.join("data");
    std::fs::create_dir_all(&data).unwrap();
    // one start, 40 s of 180 run, then the host was off for a week
    // (or its clock jumped a year ahead): the estimate is long past
    for deadline in [now_s() - 7 * 86_400, 1, now_s() + 400 * 86_400] {
        UpdateFile {
            from: "0.1.0".into(),
            to: "0.2.0".into(),
            state: UpdateState::Trial,
            attempts: 1,
            trial_s: 180,
            ran_s: 40,
            deadline,
            started: now_s() - 8 * 86_400,
            from_schemas: BTreeMap::from([("registry".into(), 20)]),
            to_schemas: BTreeMap::from([("registry".into(), 21)]),
            ..Default::default()
        }
        .save(&data)
        .unwrap();
        assert_eq!(guard(&l, &data, "0.1.0", None).unwrap(), Guarded::Nothing);
        let u = UpdateFile::load(&data).unwrap();
        assert_eq!((u.state, u.attempts, u.ran_s), (UpdateState::Trial, 2, 40));
        assert_eq!(l.current_version().as_deref(), Some("0.2.0"));
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// The old version and the pre-update backup do not go because a clock
/// without a battery showed a late time once.
#[test]
fn one_reading_of_the_clock_removes_nothing() {
    let keep_until = 1_000_000;
    let confirmed = || UpdateFile {
        state: UpdateState::Confirmed,
        keep_until,
        ..Default::default()
    };
    // in time: nothing, however often
    let mut u = confirmed();
    assert!(!u.expire(keep_until, true, 0));
    assert!(!u.expire(keep_until - 5, false, 99_999));
    // one start with the clock years ahead: counted, nothing removed
    let mut u = confirmed();
    assert!(!u.expire(keep_until + 10 * 365 * 86_400, true, 0));
    assert_eq!(u.expired_starts, 1);
    // the clock is right again: forgotten
    assert!(!u.expire(keep_until - 1, true, 0));
    assert_eq!(u.expired_starts, 0);
    // past at two starts
    assert!(!u.expire(keep_until + 1, true, 0));
    assert!(u.expire(keep_until + 2, true, 0));
    // or for a full hour of one run (the hourly look does not count starts)
    let mut u = confirmed();
    assert!(!u.expire(keep_until + 1, true, 0));
    assert!(!u.expire(keep_until + 1800, false, 1800));
    assert_eq!(u.expired_starts, 1);
    assert!(u.expire(keep_until + 3601, false, 3600));
    // never during a trial, whatever the clock says
    let mut u = UpdateFile {
        state: UpdateState::Trial,
        keep_until: 0,
        ..Default::default()
    };
    assert!(!u.expire(u64::MAX, true, u64::MAX));
    assert!(!u.expire(u64::MAX, true, u64::MAX));
    // nor after a rollback that could not be done
    u.state = UpdateState::Failed;
    assert!(!u.expire(u64::MAX, true, u64::MAX));
    // a rollback keeps nothing
    u.state = UpdateState::RolledBack;
    assert!(u.expire(0, false, 0));
}

/// After a rollback the guard does not leave the broker on a version
/// that does not come up: three starts, then the other one.
#[cfg(unix)]
#[test]
fn a_version_that_does_not_come_up_after_a_rollback_is_changed() {
    let d = scratch("guard-starts");
    let exe = d.join("built");
    std::fs::write(&exe, b"v1").unwrap();
    let l = Layout::install(&d.join("opt"), &exe, "0.1.0", &[]).unwrap();
    std::fs::create_dir_all(l.versions().join("0.2.0")).unwrap();
    std::fs::write(l.bin_of("0.2.0"), b"v2").unwrap();
    l.switch("0.2.0").unwrap();
    let data = d.join("data");
    std::fs::create_dir_all(&data).unwrap();
    // the update moved a SCHEMA and its backup is gone: the old version
    // is started all the same, on the state as it is
    UpdateFile {
        from: "0.1.0".into(),
        to: "0.2.0".into(),
        state: UpdateState::Trial,
        failed: "link plc1 is not back".into(),
        from_schemas: BTreeMap::from([("registry".into(), 20)]),
        to_schemas: BTreeMap::from([("registry".into(), 21)]),
        stores: vec!["registry".into()],
        backup: "site-x.wyrm-backup".into(),
        backup_sha256: "0".repeat(64),
        ..Default::default()
    }
    .save(&data)
    .unwrap();
    let run = || guard(&l, &data, "0.1.0", None).unwrap();
    let r = run();
    assert!(
        matches!(&r, Guarded::Stuck(why) if why.contains("was not restored")),
        "{r:?}"
    );
    assert_eq!(l.current_version().as_deref(), Some("0.1.0"));
    let u = UpdateFile::load(&data).unwrap();
    assert_eq!(u.state, UpdateState::Failed);
    assert!(
        u.reason
            .contains("wyrmd 0.1.0 runs on the state wyrmd 0.2.0 left"),
        "{}",
        u.reason
    );
    assert!(!u.restored && !u.settled);
    // it does not come up (it cannot read that state): three starts
    for n in 1..=MAX_ATTEMPTS {
        assert_eq!(run(), Guarded::Nothing);
        assert_eq!(UpdateFile::load(&data).unwrap().starts, n);
        assert_eq!(l.current_version().as_deref(), Some("0.1.0"));
    }
    // then the version that can read it
    let r = run();
    assert!(
        matches!(&r, Guarded::Stuck(why) if why.contains("wyrmd 0.2.0 is current")),
        "{r:?}"
    );
    assert_eq!(l.current_version().as_deref(), Some("0.2.0"));
    // and so on, three starts each, until one comes up and says so
    for _ in 0..MAX_ATTEMPTS {
        assert_eq!(run(), Guarded::Nothing);
    }
    assert!(matches!(run(), Guarded::Stuck(_)));
    assert_eq!(l.current_version().as_deref(), Some("0.1.0"));
    let mut u = UpdateFile::load(&data).unwrap();
    u.settled = true;
    u.starts = 0;
    u.save(&data).unwrap();
    for _ in 0..10 {
        assert_eq!(run(), Guarded::Nothing);
    }
    assert_eq!(l.current_version().as_deref(), Some("0.1.0"));
    assert_eq!(UpdateFile::load(&data).unwrap().starts, 0);
    let _ = std::fs::remove_dir_all(&d);
}

/// A broker that updates itself starts only a binary that a pinned key
/// signed, or that was put there by hand.
#[cfg(unix)]
#[test]
fn the_guard_starts_only_a_verified_binary() {
    let d = scratch("guard-verify");
    let exe = d.join("built");
    std::fs::write(&exe, b"v1").unwrap();
    let l = Layout::install(&d.join("opt"), &exe, "0.1.0", &[]).unwrap();
    let data = d.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let pinned = [key(1).verifying_key()];
    let run = || guard(&l, &data, "0.1.0", Some(&pinned));
    // put there by hand: named with its hash in bin/trusted.json
    assert_eq!(run().unwrap(), Guarded::Nothing);
    l.verify("0.1.0", &pinned).unwrap();
    // a release that was unpacked: its signed document names the hash
    let signed_version = |version: &str, bin: &[u8], signer: &SigningKey, says: &str| {
        let dir = l.versions().join(version);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(BIN), bin).unwrap();
        let mut r = release(says);
        let asset = r.targets.remove("x86_64-unknown-linux-musl").unwrap();
        r.targets.insert(
            target(),
            Asset {
                bin_sha256: wyrm_core::hex::sha256_hex(bin),
                ..asset
            },
        );
        let doc = serde_json::to_vec(&r).unwrap();
        keep_release(&l.versions(), version, &doc, &sign_release(&doc, signer)).unwrap();
    };
    signed_version("0.2.0", b"v2", &key(1), "0.2.0");
    l.verify("0.2.0", &pinned).unwrap();
    l.switch("0.2.0").unwrap();
    assert_eq!(run().unwrap(), Guarded::Nothing);
    assert_eq!(l.current_version().as_deref(), Some("0.2.0"));

    // the binary is replaced: not started. The update is confirmed: the
    // version that ran wrote files the older one may refuse (a batch announced
    // in the audit anchor), so the guard does not go back to it and starts
    // nothing (#153)
    let update = |state| UpdateFile {
        from: "0.1.0".into(),
        to: "0.2.0".into(),
        state,
        ..Default::default()
    };
    update(UpdateState::Confirmed).save(&data).unwrap();
    std::fs::write(l.bin_of("0.2.0"), b"evil").unwrap();
    let err = l.verify("0.2.0", &pinned).unwrap_err();
    assert!(
        matches!(unverified(&err), Some(Unverified::BinaryMismatch)),
        "{err}"
    );
    let err = run().unwrap_err();
    assert!(matches!(&err, LayoutError::NothingVerified(_)), "{err}");
    assert_eq!(l.current_version().as_deref(), Some("0.2.0"));
    for settled in [UpdateState::RolledBack, UpdateState::Failed] {
        UpdateFile {
            settled: true,
            ..update(settled)
        }
        .save(&data)
        .unwrap();
        assert!(run().is_err(), "{settled:?}, settled");
        assert_eq!(l.current_version().as_deref(), Some("0.2.0"));
    }
    // in its trial the older version may start next (the journal is written
    // in the form it opens): the other version of the update, which
    // verifies, is made current
    update(UpdateState::Trial).save(&data).unwrap();
    assert_eq!(run().unwrap(), Guarded::Nothing);
    assert_eq!(l.current_version().as_deref(), Some("0.1.0"));
    let u = UpdateFile::load(&data).unwrap();
    assert_eq!(u.state, UpdateState::Failed);
    assert!(u.settled);
    assert!(
        u.reason.contains("not verified") && u.reason.contains("wyrmd 0.1.0 is current"),
        "{}",
        u.reason
    );
    // both replaced: nothing is started, and the guard says why
    std::fs::write(l.bin_of("0.1.0"), b"evil too").unwrap();
    let err = run().unwrap_err();
    assert!(
        // 0.1.0 was put there by hand: with another binary it has no
        // signed release to be verified by
        matches!(&err, LayoutError::NothingVerified(why)
            if matches!(unverified(why), Some(Unverified::File(PlainFileError::File(_))))),
        "{err}"
    );
    std::fs::write(l.bin_of("0.1.0"), b"v1").unwrap();
    assert!(run().is_ok());

    // what does not make a binary verified
    let refused = |why: &dyn Fn(&LayoutError) -> bool| {
        let err = l.verify("0.2.0", &pinned).unwrap_err();
        assert!(why(&err), "{err}");
    };
    // a release another key signed
    signed_version("0.2.0", b"v2", &key(2), "0.2.0");
    refused(&|e| {
        matches!(
            unverified(e),
            Some(Unverified::Release(ReleaseError::NotSigned))
        )
    });
    // a signed release of another version beside the binary
    signed_version("0.2.0", b"v2", &key(1), "0.3.0");
    refused(&|e| matches!(unverified(e), Some(Unverified::OtherVersion(v)) if v == "0.3.0"));
    // no release document at all
    signed_version("0.2.0", b"v2", &key(1), "0.2.0");
    std::fs::remove_file(l.versions().join("0.2.0").join(RELEASE_DOC)).unwrap();
    refused(&|e| {
        matches!(
            unverified(e),
            Some(Unverified::File(PlainFileError::File(f)))
                if f.source.kind() == std::io::ErrorKind::NotFound
        )
    });
    // the binary is a link to a file that would verify
    signed_version("0.2.0", b"v2", &key(1), "0.2.0");
    std::fs::rename(l.bin_of("0.2.0"), d.join("real")).unwrap();
    std::os::unix::fs::symlink(d.join("real"), l.bin_of("0.2.0")).unwrap();
    refused(&|e| matches!(e, LayoutError::BinaryNotPlain(_)));
    // no key pinned: nothing signed is trusted (the hand-put one still is)
    std::fs::remove_file(l.bin_of("0.2.0")).unwrap();
    std::fs::rename(d.join("real"), l.bin_of("0.2.0")).unwrap();
    let err = l.verify("0.2.0", &[]).unwrap_err();
    assert!(
        matches!(
            unverified(&err),
            Some(Unverified::Release(ReleaseError::NoPinnedKey))
        ),
        "{err}"
    );
    l.verify("0.1.0", &[]).unwrap();

    // the guard a root step keeps: the verified binary of the current
    // version, read once
    l.switch("0.2.0").unwrap();
    assert!(l.refresh_guard_verified(&pinned).unwrap());
    assert_eq!(std::fs::read(l.guard()).unwrap(), b"v2");
    assert!(
        !l.refresh_guard_verified(&pinned).unwrap(),
        "already that binary"
    );
    std::fs::write(l.bin_of("0.2.0"), b"evil").unwrap();
    let err = l.refresh_guard_verified(&pinned).unwrap_err();
    assert!(
        matches!(unverified(&err), Some(Unverified::BinaryMismatch)),
        "{err}"
    );
    assert_eq!(
        std::fs::read(l.guard()).unwrap(),
        b"v2",
        "the guard is left"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// The documented unit has `UMask=0077` and root writes the guard there: the broker's user
/// must still be able to run it. The umask is the process's own, so the test runs itself
/// again under a shell that sets it.
#[cfg(unix)]
#[test]
fn the_guard_can_be_run_whatever_the_umask() {
    use std::os::unix::fs::PermissionsExt;
    const UNDER: &str = "WYRM_TEST_UNDER_UMASK";
    if std::env::var_os(UNDER).is_none() {
        let out = std::process::Command::new("sh")
            .args(["-c", "umask 077; exec \"$0\" \"$@\""])
            .arg(std::env::current_exe().unwrap())
            .args(["the_guard_can_be_run_whatever_the_umask", "--nocapture"])
            .env(UNDER, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
        return;
    }
    let mode = |p: &Path| p.metadata().unwrap().permissions().mode() & 0o777;
    let d = scratch("umask");
    let bin = d.join("wyrmd");
    std::fs::write(&bin, b"v1").unwrap();
    assert_eq!(mode(&bin), 0o600, "the umask is not in force");
    let l = Layout::install(&d.join("wyrm"), &bin, "0.1.0", &[]).unwrap();
    assert_eq!(mode(&l.bin_of("0.1.0")), 0o755);
    assert_eq!(mode(&l.guard()), 0o755);
    assert_eq!(mode(&l.trusted()), 0o644);

    // another binary is there: the guard is written anew
    std::fs::write(l.guard(), b"old").unwrap();
    assert!(l.refresh_guard_verified(&[]).unwrap());
    assert_eq!(mode(&l.guard()), 0o755);
    // the same binary, left 0700 by an older version: the mode is put right
    std::fs::set_permissions(l.guard(), std::fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!l.refresh_guard_verified(&[]).unwrap());
    assert_eq!(mode(&l.guard()), 0o755);
    let _ = std::fs::remove_dir_all(&d);
}

/// The archive may not bring the files the broker keeps beside the
/// binary, and the binary must be the one the signed release names.
#[test]
fn the_binary_in_an_archive_is_the_one_the_release_names() {
    let d = scratch("binhash");
    let versions = d.join("versions");
    let good = tar_entry("wyrmd", b'0', 0o755, b"binary");
    // the archive is the one of the release, the binary in it is not
    let (path, mut asset) = asset_of(&d, &tar_gz(std::slice::from_ref(&good)));
    asset.bin_sha256 = "0".repeat(64);
    let err = unpack(&path, &asset, &versions, "0.2.0").unwrap_err();
    assert!(matches!(err, ArchiveError::BinaryMismatch), "{err}");
    assert!(!versions.join("0.2.0").exists() && !versions.join(".0.2.0.part").exists());
    for name in [RELEASE_DOC, RELEASE_SIG] {
        let entries = [good.clone(), tar_entry(name, b'0', 0o644, b"{}")];
        let (path, asset) = asset_of(&d, &tar_gz(&entries));
        let err = unpack(&path, &asset, &versions, "0.2.0").unwrap_err();
        assert!(entry(Refused::Reserved)(&err), "{err}");
    }
    // a release without the binary's hash is no release
    let mut r = release("0.2.0");
    r.targets
        .get_mut("x86_64-unknown-linux-musl")
        .unwrap()
        .bin_sha256 = String::new();
    assert!(matches!(
        r.check(),
        Err(ReleaseError::Asset {
            fault: AssetFault::BinSha256,
            ..
        })
    ));
    let _ = std::fs::remove_dir_all(&d);
}

#[cfg(unix)]
#[tokio::test]
async fn a_binary_runs_with_no_environment_and_a_time_limit() {
    let d = scratch("run");
    let script = d.join("tool");
    std::fs::write(
        &script,
        "#!/bin/sh\nif [ \"$1\" = slow ]; then sleep 30; fi\n\
             if [ \"$1\" = bad ]; then echo broken >&2; exit 3; fi\n\
             echo \"env:${WYRM_TEST_LEAK:-none}:$1\"\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::env::set_var("WYRM_TEST_LEAK", "leaked");
    let t = std::time::Duration::from_secs(10);
    // an argument with shell characters is one argument, not a command
    let out = run_binary(&script, &["a b; echo x".into()], t)
        .await
        .unwrap();
    assert_eq!(out.trim(), "env:none:a b; echo x");
    let err = run_binary(&script, &["bad".into()], t).await.unwrap_err();
    assert!(
        matches!(&err, RunError::Failed { status, said, .. }
            if status.code() == Some(3) && said == "broken"),
        "{err}"
    );
    // the last 800 characters start inside the user part of a URL: it is shown as
    // everywhere, without that part
    let long = "x".repeat(785);
    std::fs::write(
        &script,
        format!("#!/bin/sh\necho 'at https://user:s3cret@h/ {long}' >&2; exit 3\n"),
    )
    .unwrap();
    let err = run_binary(&script, &[], t).await.unwrap_err();
    assert!(
        matches!(&err, RunError::Failed { said, .. }
            if *said == format!("at https://h/ {long}")),
        "{err}"
    );
    std::fs::write(&script, "#!/bin/sh\nsleep 30\n").unwrap();
    let err = run_binary(
        &script,
        &["slow".into()],
        std::time::Duration::from_millis(300),
    )
    .await
    .unwrap_err();
    assert!(matches!(err, RunError::Timeout { secs: 0, .. }), "{err}");
    let _ = std::fs::remove_dir_all(&d);
}

/// #153: the states in which the guard may start the other version of an
/// update next, so the older one may open the files.
#[test]
fn the_previous_version_may_start_in_these_states() {
    use UpdateState as S;
    let u = |state, rollback: &str, settled| UpdateFile {
        from: "0.1.0".into(),
        to: "0.2.0".into(),
        state,
        rollback: rollback.into(),
        settled,
        ..Default::default()
    };
    for (f, may) in [
        (u(S::Trial, "", false), true),
        (u(S::Confirmed, "", false), false),
        (u(S::Confirmed, "user:root", false), true),
        (u(S::RolledBack, "", false), true),
        (u(S::RolledBack, "user:root", true), false),
        (u(S::Failed, "", false), true),
        (u(S::Failed, "", true), false),
    ] {
        assert_eq!(f.previous_may_start(), may, "{f:?}");
    }
}
