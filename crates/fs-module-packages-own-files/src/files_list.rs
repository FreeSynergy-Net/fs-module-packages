//! Pattern: Iterator over a tree - the regular files below a folder with their checksums (`sha256:<hex>`), their sizes and their
//! permission bits. Links and special files are not part of a package.
//! Written with AI help (Claude Sonnet 5.5).

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::manifest::FileRecord;

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

pub(crate) fn hash_file(path: &Path) -> std::io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut sum = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        sum.update(&buf[..n]);
    }
    Ok(format!("sha256:{}", hex(&sum.finalize())))
}

#[cfg(unix)]
pub(crate) fn mode_of(meta: &fs::Metadata) -> u32 {
    std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o7777
}

#[cfg(not(unix))]
pub(crate) fn mode_of(_meta: &fs::Metadata) -> u32 {
    0
}

fn walk(base: &Path, dir: &Path, out: &mut Vec<FileRecord>) -> std::io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let meta = fs::symlink_metadata(entry.path())?;
        if meta.is_dir() {
            walk(base, &entry.path(), out)?;
        } else if meta.is_file() {
            let rel = entry
                .path()
                .strip_prefix(base)
                .map_err(std::io::Error::other)?
                .to_owned();
            out.push(FileRecord {
                path: rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/"),
                hash: hash_file(&entry.path())?,
                size: meta.len(),
                mode: mode_of(&meta),
            });
        }
    }
    Ok(())
}

/// Every regular file below `dir` with its checksum, sorted by path. Links and special files are not part of a package.
///
/// # Errors
/// `io::Error` when a file cannot be read.
pub fn collect(dir: &Path) -> std::io::Result<Vec<FileRecord>> {
    let mut out = Vec::new();
    walk(dir, dir, &mut out)?;
    out.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(out)
}

pub(crate) fn package_dir(root: &Path, name: &str, version: &str) -> PathBuf {
    root.join("packages").join(name).join(version)
}
