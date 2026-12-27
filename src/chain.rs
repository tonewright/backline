// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fixed legacy chain paths. A released inventory must account for the entire chain.

use std::{fs::File, io};

use cap_fs_ext::DirExt;
use cap_std::fs::Dir;

use crate::{Error, Result, catalog::Slot, files};

pub(crate) const ROOT: &str = "overtone-chain";
pub(crate) const KEPT: &str = "overtone-chain/kept/game/dxcompiler.dll";
pub(crate) const NAMES: [&str; 3] = [ROOT, Slot::ReshadeDxgi.name(), Slot::ReshadeD3d12.name()];

pub(crate) fn inactive(dir: &Dir) -> Result<bool> {
    let chain = dir.open_dir_nofollow(ROOT)?;
    for entry in chain.entries()? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() || !matches!(entry.file_name().to_str(), Some("off" | "kept")) {
            return Ok(false);
        }
    }
    Ok(true)
}

#[derive(Clone, Copy, PartialEq)]
enum Inventory {
    Legacy,
    Released,
}

fn compiler(dir: &Dir, inventory: Inventory) -> Result<Option<(Dir, &'static str)>> {
    let mut parent = dir.try_clone()?;
    let mut path = KEPT.split('/').enumerate().peekable();
    while let Some((depth, name)) = path.next() {
        if inventory == Inventory::Released && depth > 0 {
            for entry in parent.entries()? {
                if entry?.file_name() != name {
                    return Err(Error::InventoryChanged);
                }
            }
        }
        if path.peek().is_none() {
            return Ok(Some((parent, name)));
        }
        parent = match parent.open_dir_nofollow(name) {
            Ok(dir) => dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
    }
    Err(Error::Record)
}

pub(crate) fn backup(dir: &Dir) -> Result<Option<File>> {
    let Some((parent, name)) = compiler(dir, Inventory::Legacy)? else { return Ok(None) };
    files::open(&parent, name)
}

pub(crate) fn released_digest(dir: &Dir) -> Result<Option<String>> {
    let Some((parent, name)) = compiler(dir, Inventory::Released)? else { return Ok(None) };
    files::digest(&parent, name)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn only_a_release_requires_the_chain_to_contain_just_the_backup() {
        let temp = tempfile::tempdir().unwrap();
        let dir = files::directory(temp.path()).unwrap();
        assert!(released_digest(&dir).unwrap().is_none());
        let file = temp.path().join(KEPT);
        assert_eq!(file.file_name().unwrap(), Slot::Compiler.name());
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, b"original").unwrap();
        let hash = files::hash(b"original");
        assert_eq!(released_digest(&dir).unwrap(), Some(hash.clone()));
        for extra in ["off", "kept/other", "kept/game/extra"] {
            let path = temp.path().join(ROOT).join(extra);
            fs::create_dir(&path).unwrap();
            assert!(inactive(&dir).unwrap());
            assert!(matches!(released_digest(&dir), Err(Error::InventoryChanged)));
            let input = backup(&dir).unwrap().unwrap();
            assert_eq!(files::transfer(input, io::sink()).unwrap().0, hash);
            fs::remove_dir(path).unwrap();
        }
        fs::hard_link(&file, temp.path().join("alias")).unwrap();
        assert!(matches!(released_digest(&dir), Err(Error::UnsafePath(_))));
        assert!(matches!(backup(&dir), Err(Error::UnsafePath(_))));
    }
}
