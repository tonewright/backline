// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use cap_fs_ext::{FollowSymlinks, MetadataExt, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions};
use ring::{digest, rand::SecureRandom};
use serde::{Serialize, de::DeserializeOwned};

use crate::{Error, Result};

pub(crate) const ARTIFACT_LIMIT: u64 = 512 * 1024 * 1024;
pub(crate) const INDEX_LIMIT: u64 = 16 * 1024 * 1024;
const RECORD_SIZE_LIMIT: usize = 1024 * 1024;

const TOKEN_BYTES: usize = 24;
pub(crate) const TOKEN_HEX_LEN: usize = TOKEN_BYTES * 2;
pub(crate) const SHA256_HEX_LEN: usize = digest::SHA256_OUTPUT_LEN * 2;

pub(crate) fn absolute(path: &Path) -> Result<PathBuf> {
    let missing = || Error::Setup("expected an absolute existing directory");
    if !path.is_absolute() {
        return Err(missing());
    }
    match fs::metadata(path) {
        Ok(info) if info.is_dir() => Ok(path.canonicalize()?),
        Ok(_) => Err(missing()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Err(missing()),
        Err(e) => Err(e.into()),
    }
}

pub(crate) fn directory(path: &Path) -> Result<Dir> {
    Ok(Dir::open_ambient_dir(path, cap_std::ambient_authority())?)
}

pub(crate) fn token() -> Result<String> {
    let mut bytes = [0; TOKEN_BYTES];
    ring::rand::SystemRandom::new().fill(&mut bytes).map_err(|_| Error::Record)?;
    Ok(hex::encode(bytes))
}

pub(crate) fn hash(bytes: &[u8]) -> String {
    hex::encode(digest::digest(&digest::SHA256, bytes))
}

pub(crate) fn fingerprint(value: &impl Serialize) -> Result<String> {
    Ok(hash(&serde_json::to_vec(value).map_err(|_| Error::Record)?))
}

pub(crate) fn valid_digest(hex: &str) -> bool {
    valid_hex(hex, SHA256_HEX_LEN)
}

pub(crate) fn valid_token(hex: &str) -> bool {
    valid_hex(hex, TOKEN_HEX_LEN)
}

pub(crate) fn valid_hex(hex: &str, len: usize) -> bool {
    hex.len() == len && hex.bytes().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

pub(crate) fn private_temp(dir: &Dir, name: &str) -> Result<cap_std::fs::File> {
    let mut opts = OpenOptions::new();
    #[cfg(unix)]
    {
        use cap_std::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    Ok(dir.open_with(name, opts.write(true).create_new(true))?)
}

pub(crate) fn required(dir: &Dir, name: &str) -> Result<File> {
    open(dir, name)?.ok_or(Error::Setup("a required file is missing"))
}

pub(crate) fn open(dir: &Dir, name: &str) -> Result<Option<File>> {
    open_bounded(dir, name, u64::MAX)
}

fn open_bounded(dir: &Dir, name: &str, limit: u64) -> Result<Option<File>> {
    match dir.symlink_metadata(name) {
        Ok(info) if !info.is_file() => return Err(Error::UnsafePath(name.into())),
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
        _ => {}
    }
    let file = dir.open_with(name, OpenOptions::new().read(true).follow(FollowSymlinks::No))?;
    let info = file.metadata()?;
    if !info.is_file() || info.nlink() != 1 {
        return Err(Error::UnsafePath(name.into()));
    }
    if info.len() > limit {
        return Err(Error::Release("file exceeds the size limit"));
    }
    Ok(Some(file.into_std()))
}

pub(crate) fn read(dir: &Dir, name: &str, limit: u64) -> Result<Vec<u8>> {
    read_bounded(required(dir, name)?, limit)
}

pub(crate) fn read_bounded(file: File, limit: u64) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(Error::Record);
    }
    Ok(bytes)
}

pub(crate) fn transfer(mut source: impl Read, mut output: impl Write) -> Result<(String, u64)> {
    let mut context = digest::Context::new(&digest::SHA256);
    let mut size = 0;
    let mut buffer = vec![0; 128 * 1024];
    loop {
        let n = source.read(&mut buffer)?;
        if n == 0 {
            return Ok((hex::encode(context.finish()), size));
        }
        size += n as u64;
        if size > ARTIFACT_LIMIT {
            return Err(Error::Release("file exceeds the size limit"));
        }
        context.update(&buffer[..n]);
        output.write_all(&buffer[..n])?;
    }
}

pub(crate) fn digest(dir: &Dir, name: &str) -> Result<Option<String>> {
    Ok(content(dir, name)?.map(|(hash, _)| hash))
}

pub(crate) fn content(dir: &Dir, name: &str) -> Result<Option<(String, u64)>> {
    open_bounded(dir, name, ARTIFACT_LIMIT)?.map(|f| transfer(f, io::sink())).transpose()
}

pub(crate) fn record<T: DeserializeOwned>(base: &Path, name: &str) -> Result<Option<T>> {
    let dir = directory(base)?;
    let Some(file) = open(&dir, name)? else { return Ok(None) };
    let bytes = read_bounded(file, RECORD_SIZE_LIMIT as u64)?;
    serde_json::from_slice(&bytes).map(Some).map_err(|_| Error::Record)
}

pub(crate) fn save(base: &Path, name: &str, value: &impl Serialize) -> Result<()> {
    let mut file = tempfile::NamedTempFile::new_in(base)?;
    let bytes = serde_json::to_vec(value).map_err(|_| Error::Record)?;
    if bytes.len() > RECORD_SIZE_LIMIT {
        return Err(Error::Record);
    }
    file.write_all(&bytes)?;
    file.as_file().sync_all()?;
    file.persist(base.join(name)).map_err(|e| e.error)?;
    sync_path(base)
}

pub(crate) fn sync_path(path: &Path) -> Result<()> {
    #[cfg(unix)]
    sync(&directory(path)?)?;
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

pub(crate) fn sync(dir: &Dir) -> Result<()> {
    #[cfg(unix)]
    // Linux directory capabilities can be O_PATH descriptors, which cannot be flushed.
    dir.open(".")?.sync_all()?;
    #[cfg(not(unix))]
    let _ = dir;
    Ok(())
}

pub(crate) fn cache(base: &Path, source: impl Read, expected: &str, size: Option<u64>) -> Result<()> {
    if !valid_digest(expected) {
        return Err(Error::Record);
    }
    let mut file = tempfile::NamedTempFile::new_in(base)?;
    let (digest, bytes) = transfer(source, &mut file)?;
    if digest != expected || size.is_some_and(|s| s != bytes) {
        return Err(Error::Release("payload changed or failed verification"));
    }
    file.as_file().sync_all()?;
    file.persist(base.join(expected)).map_err(|e| e.error)?;
    sync_path(base)
}

pub(crate) fn state(path: &Path) -> Result<PathBuf> {
    if !path.is_absolute() {
        return Err(Error::Setup("expected an absolute state directory"));
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(path)?;
    absolute(path)
}
