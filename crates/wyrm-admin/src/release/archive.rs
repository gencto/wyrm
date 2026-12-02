//! The `.tar.gz` of a release: a bounded unpack of plain files and the pack
//! of the release tooling.

use super::*;

/// An octal number field of a tar header.
fn octal(field: &[u8]) -> Option<u64> {
    if field.first().is_some_and(|b| b & 0x80 != 0) {
        // base-256: sizes no archive of ours has
        return None;
    }
    let text: Vec<u8> = field
        .iter()
        .copied()
        .skip_while(|b| *b == b' ')
        .take_while(|b| *b != 0 && *b != b' ')
        .collect();
    if text.is_empty() {
        return Some(0);
    }
    let mut n = 0u64;
    for b in text {
        if !(b'0'..=b'7').contains(&b) {
            return None;
        }
        n = n.checked_mul(8)?.checked_add(u64::from(b - b'0'))?;
    }
    Some(n)
}

/// Unpack the tar stream `src` into the new, empty directory `dir`: plain
/// files only, by plain name, the binary [`BIN`] among them. Nothing of a
/// header but the name, the size, the type and the binary's execute bit is
/// used. Returns the names written.
fn untar(src: &mut impl Read, dir: &Path) -> Result<Vec<String>, ArchiveError> {
    let mut names: Vec<String> = Vec::new();
    let mut header = [0u8; 512];
    loop {
        let got = read_full(src, &mut header).map_err(ArchiveError::Read)?;
        if got == 0 {
            return Err(ArchiveError::NoEndMark);
        }
        if got != 512 {
            return Err(ArchiveError::CutOff(CutOff::Header));
        }
        if header.iter().all(|b| *b == 0) {
            break;
        }
        // the checksum: the sum of the header with its own field as spaces
        let want = octal(&header[148..156]).ok_or(ArchiveError::BadChecksum)?;
        let sum: u64 = header
            .iter()
            .enumerate()
            .map(|(i, b)| {
                if (148..156).contains(&i) {
                    u64::from(b' ')
                } else {
                    u64::from(*b)
                }
            })
            .sum();
        if sum != want {
            return Err(ArchiveError::BadChecksum);
        }
        let name_raw: Vec<u8> = header[..100]
            .iter()
            .copied()
            .take_while(|b| *b != 0)
            .collect();
        let name =
            String::from_utf8(name_raw).map_err(|e| ArchiveError::NameNotUtf8(e.utf8_error()))?;
        let shown: String = name.chars().take(64).collect();
        let refused = |name: String, refused: Refused| ArchiveError::Entry { name, refused };
        // ustar's prefix field: a longer path, never ours
        if header[345] != 0 {
            return Err(refused(shown, Refused::Path));
        }
        match header[156] {
            0 | b'0' => {}
            b'1' => return Err(refused(shown, Refused::HardLink)),
            b'2' => return Err(refused(shown, Refused::SymbolicLink)),
            b'3' | b'4' | b'6' => return Err(refused(shown, Refused::Device)),
            b'5' => return Err(refused(shown, Refused::Directory)),
            t => return Err(refused(shown, Refused::Type(t as char))),
        }
        let name = name.strip_prefix("./").unwrap_or(&name).to_owned();
        if !plain_name(&name, 64) {
            return Err(refused(shown, Refused::NotPlainName));
        }
        if name == RELEASE_DOC || name == RELEASE_SIG {
            return Err(refused(name, Refused::Reserved));
        }
        if names.contains(&name) {
            return Err(refused(name, Refused::Twice));
        }
        if names.len() >= MAX_FILES {
            return Err(ArchiveError::TooManyFiles);
        }
        let size = octal(&header[124..136]).ok_or(ArchiveError::BadSize)?;
        let is_bin = name == BIN;
        let max = if is_bin { MAX_BINARY } else { MAX_EXTRA };
        if size > max {
            return Err(ArchiveError::EntryTooLarge { name, size, max });
        }
        let mode = octal(&header[100..108]).unwrap_or(0);
        if is_bin && (size == 0 || mode & 0o100 == 0) {
            return Err(ArchiveError::NotExecutable);
        }
        // the mode is the broker's: 0755 for the binary, 0644 for the rest
        let path = dir.join(&name);
        let mut out =
            new_file(&path, if is_bin { 0o755 } else { 0o644 }).map_err(|e| io(&path, e))?;
        let mut left = size;
        let mut buf = vec![0u8; 1 << 16];
        while left > 0 {
            let want = left.min(buf.len() as u64) as usize;
            let n = read_full(src, &mut buf[..want]).map_err(ArchiveError::Read)?;
            if n != want {
                return Err(ArchiveError::CutOff(CutOff::In(name)));
            }
            out.write_all(&buf[..n]).map_err(|e| io(&path, e))?;
            left -= n as u64;
        }
        out.sync_all().map_err(|e| io(&path, e))?;
        let pad = (512 - (size % 512)) % 512;
        if pad > 0 {
            let n = read_full(src, &mut buf[..pad as usize]).map_err(ArchiveError::Read)?;
            if n as u64 != pad {
                return Err(ArchiveError::CutOff(CutOff::After(name)));
            }
        }
        names.push(name);
    }
    // after the end mark: zero blocks only
    let mut rest = 0usize;
    let mut buf = vec![0u8; 1 << 14];
    loop {
        let n = src.read(&mut buf).map_err(ArchiveError::Read)?;
        if n == 0 {
            break;
        }
        rest += n;
        if rest > 1 << 20 || buf[..n].iter().any(|b| *b != 0) {
            return Err(ArchiveError::DataAfterEnd);
        }
    }
    if !names.iter().any(|n| n == BIN) {
        return Err(ArchiveError::NoBinary);
    }
    Ok(names)
}

/// Check `archive` against `asset` (size and SHA-256, before anything is
/// unpacked) and unpack it as `<versions>/<version>`. The files go into a
/// new directory `<versions>/.<version>.part`, each created new, and the
/// directory is renamed into place once all of it is on disk. A directory of
/// that version that exists already is replaced: the caller makes sure it
/// is not the one that runs. Returns the binary's path.
pub fn unpack(
    archive: &Path,
    asset: &Asset,
    versions: &Path,
    version: &str,
) -> Result<PathBuf, ArchiveError> {
    check_version(version)?;
    let (sha, size) = sha256_file(archive)?;
    if size != asset.size {
        return Err(ArchiveError::SizeMismatch {
            size,
            want: asset.size,
        });
    }
    if sha != asset.sha256 {
        return Err(ArchiveError::HashMismatch);
    }
    if size > MAX_ARCHIVE {
        return Err(ArchiveError::TooLarge);
    }
    std::fs::create_dir_all(versions).map_err(|e| io(versions, e))?;
    let part = versions.join(format!(".{version}.part"));
    if part.symlink_metadata().is_ok() {
        std::fs::remove_dir_all(&part)
            .or_else(|_| std::fs::remove_file(&part))
            .map_err(|e| io(&part, e))?;
    }
    new_dir(&part, 0o755).map_err(|e| io(&part, e))?;
    let unpacked = (|| -> Result<Vec<String>, ArchiveError> {
        let f = std::fs::File::open(archive).map_err(|e| io(archive, e))?;
        // what the archive may unpack to, with room for the headers
        let limit = MAX_BINARY + (MAX_FILES as u64) * (MAX_EXTRA + 1024) + (2 << 20);
        let mut gz = flate2::read::GzDecoder::new(f).take(limit);
        untar(&mut gz, &part)
    })();
    let unpacked = unpacked.and_then(|_| {
        // what the signed release says the binary is
        let (bin, _) = sha256_file(&part.join(BIN))?;
        if bin == asset.bin_sha256 {
            Ok(())
        } else {
            Err(ArchiveError::BinaryMismatch)
        }
    });
    if let Err(e) = unpacked {
        wyrm_core::files::discard_dir(&part);
        return Err(e);
    }
    sync_dir(&part)?;
    let dest = versions.join(version);
    if dest.symlink_metadata().is_ok() {
        std::fs::remove_dir_all(&dest)
            .or_else(|_| std::fs::remove_file(&dest))
            .map_err(|e| io(&dest, e))?;
    }
    std::fs::rename(&part, &dest).map_err(|e| io(&dest, e))?;
    sync_dir(versions)?;
    Ok(dest.join(BIN))
}

/// The header of one tar entry.
pub(super) fn tar_header(name: &str, kind: u8, mode: u32, size: u64) -> [u8; 512] {
    let mut h = [0u8; 512];
    h[..name.len().min(100)].copy_from_slice(&name.as_bytes()[..name.len().min(100)]);
    h[100..108].copy_from_slice(format!("{mode:07o}\0").as_bytes());
    h[108..116].copy_from_slice(b"0000000\0");
    h[116..124].copy_from_slice(b"0000000\0");
    h[124..136].copy_from_slice(format!("{size:011o}\0").as_bytes());
    h[136..148].copy_from_slice(b"00000000000\0");
    h[148..156].copy_from_slice(b"        ");
    h[156] = kind;
    h[257..263].copy_from_slice(b"ustar\0");
    h[263..265].copy_from_slice(b"00");
    let sum: u32 = h.iter().map(|b| u32::from(*b)).sum();
    h[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    h
}

/// Write the archive of the binary at `bin` and the small files `extras`
/// to `out` (the release tooling; streamed); its asset (file name, SHA-256,
/// size). No owner, time or mode of the build host goes into it.
pub fn pack(
    bin: &Path,
    extras: &[(&str, &[u8])],
    out: &Path,
    level: flate2::Compression,
) -> Result<Asset, ArchiveError> {
    let size = std::fs::metadata(bin).map_err(|e| io(bin, e))?.len();
    if size == 0 || size > MAX_BINARY {
        return Err(ArchiveError::BinarySize(bin.to_owned()));
    }
    for (name, data) in extras {
        if !plain_name(name, 64) || *name == BIN || data.len() as u64 > MAX_EXTRA {
            return Err(ArchiveError::Extra((*name).to_owned()));
        }
    }
    let f = std::fs::File::create(out).map_err(|e| io(out, e))?;
    let mut gz = flate2::GzBuilder::new().mtime(0).write(f, level);
    let werr = |e: std::io::Error| io(out, e);
    gz.write_all(&tar_header(BIN, b'0', 0o755, size))
        .map_err(werr)?;
    let mut src = std::fs::File::open(bin).map_err(|e| io(bin, e))?;
    std::io::copy(&mut src, &mut gz).map_err(werr)?;
    gz.write_all(&vec![0u8; ((512 - size % 512) % 512) as usize])
        .map_err(werr)?;
    for (name, data) in extras {
        gz.write_all(&tar_header(name, b'0', 0o644, data.len() as u64))
            .map_err(werr)?;
        gz.write_all(data).map_err(werr)?;
        gz.write_all(&vec![0u8; (512 - data.len() % 512) % 512])
            .map_err(werr)?;
    }
    gz.write_all(&[0u8; 1024]).map_err(werr)?;
    gz.finish().map_err(werr)?.sync_all().map_err(werr)?;
    let (sha256, size) = sha256_file(out)?;
    if size > MAX_ARCHIVE {
        return Err(ArchiveError::TooLarge);
    }
    Ok(Asset {
        file: out
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        sha256,
        size,
        url: String::new(),
        bin_sha256: sha256_file(bin)?.0,
    })
}
