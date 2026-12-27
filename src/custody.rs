// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only side of Overtone's handoff v1. The lock belongs to both writers.

use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::io;
use std::path::PathBuf;

use cap_fs_ext::{DirExt, FollowSymlinks, MetadataExt, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions};
use serde::Deserialize;

use crate::plan::Observation;
use crate::release::Slot;
use crate::store::Record;
use crate::{Deployment, Error, Game, Intent, Placement, Result, files};

const KEPT: &str = "overtone-chain/kept/game/dxcompiler.dll";

// Only these five fields have a stable interpretation. Bind the entire document to approval.
#[derive(Deserialize)]
struct Handoff {
    format: u32,
    identity: [u64; 2],
    to: String,
    state: String,
    #[serde(deserialize_with = "inventory")]
    after: BTreeMap<String, String>,
}

fn inventory<'de, D: serde::Deserializer<'de>>(input: D) -> std::result::Result<BTreeMap<String, String>, D::Error> {
    struct Files;
    impl<'de> serde::de::Visitor<'de> for Files {
        type Value = BTreeMap<String, String>;

        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("a unique set of released files")
        }

        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> std::result::Result<Self::Value, A::Error> {
            let mut files = BTreeMap::new();
            while let Some((name, digest)) = map.next_entry::<String, String>()? {
                if !(name == KEPT || Slot::all(Game::Wuwa).iter().any(|slot| slot.name() == name))
                    || !files::valid(&digest, 64) || files.insert(name, digest).is_some() {
                    return Err(serde::de::Error::custom("ambiguous or unsupported released inventory"));
                }
            }
            Ok(files)
        }
    }
    input.deserialize_map(Files)
}

struct Release {
    digest: String,
    after: BTreeMap<String, String>,
}

#[derive(Clone, Debug)]
pub(crate) struct Authority {
    pub local: PathBuf,
    pub store: PathBuf,
}

impl Authority {
    pub fn user() -> Result<Self> {
        Ok(Self { local: local()?, store: Deployment::user_path()? })
    }

    #[cfg(test)]
    pub fn fixture(path: &std::path::Path) -> Self {
        Self { local: path.into(), store: path.join("backline") }
    }
}

fn local() -> Result<PathBuf> {
    #[cfg(windows)]
    let path = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let path = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/share")));
    path.filter(|p| p.is_absolute()).ok_or(Error::OwnershipUnknown)
}

fn child(dir: &Dir, name: &str) -> Result<Dir> {
    match dir.create_dir(name) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.into()),
    }
    Ok(dir.open_dir_nofollow(name)?)
}

/// Held from before the registry lock through the last publication. Never serialized.
pub(crate) struct Turn {
    _lock: File,
    dir: Dir,
    name: String,
    release: Option<Release>,
}

impl Turn {
    pub fn take(store: &Deployment, key: &str) -> Result<Self> {
        let authority = store.authority.as_ref().ok_or(Error::OwnershipUnknown)?;
        if !authority.store.is_absolute() || authority.store.canonicalize().ok().as_ref() != Some(&store.base) {
            return Err(Error::SharedStoreRequired);
        }
        let local = files::directory(&files::state(&authority.local)?)?;
        let app = child(&local, if cfg!(windows) { "Overtone" } else { "overtone" })?;
        let dir = child(&app, "handoffs")?;
        let name = format!("{key}.lock");
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).follow(FollowSymlinks::No);
        let lock = dir.open_with(&name, &options)?;
        let info = lock.metadata()?;
        if !info.is_file() || info.nlink() != 1 {
            return Err(Error::OwnershipUnknown);
        }
        let lock = lock.into_std();
        lock.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => Error::Busy,
            TryLockError::Error(e) => Error::Io(e),
        })?;
        Ok(Self { _lock: lock, dir, name: format!("{key}.json"), release: None })
    }

    fn bytes(&self) -> Result<Option<Vec<u8>>> {
        files::open(&self.dir, &self.name).and_then(|file| {
            file.map(|file| files::read_bounded(file, 1024 * 1024)).transpose()
        }).map_err(|_| Error::OwnershipUnknown)
    }

    pub fn digest(&self) -> Option<&str> {
        self.release.as_ref().map(|r| r.digest.as_str())
    }

    pub fn recheck(&self) -> Result<()> {
        if self.bytes()?.as_deref().map(files::hash).as_deref() != self.digest() {
            return Err(Error::Stale);
        }
        Ok(())
    }

    pub fn validate(&mut self, identity: [u64; 2], retiring_empty: bool) -> Result<()> {
        let Some(bytes) = self.bytes()? else { return Ok(()) };
        if bytes.iter().find(|c| !c.is_ascii_whitespace()) != Some(&b'{') {
            return Err(Error::OwnershipUnknown);
        }
        let record: Handoff = serde_json::from_slice(&bytes).map_err(|_| Error::OwnershipUnknown)?;
        if record.format != 1 || record.identity != identity || record.to != "backline" {
            return Err(Error::OwnershipUnknown);
        }
        match record.state.as_str() {
            "releasing" | "returning" => Err(Error::HandoffUnfinished),
            "returned" if !retiring_empty => Err(Error::OwnedElsewhere),
            "released" | "returned" => {
                self.release = Some(Release { digest: files::hash(&bytes), after: record.after });
                Ok(())
            }
            _ => Err(Error::OwnershipUnknown),
        }
    }
}

impl Record {
    pub fn check_custody(&self, turn: &Turn) -> Result<()> {
        if let Some(expected) = &self.handoff && turn.digest() != Some(expected) {
            return Err(Error::OwnershipUnknown);
        }
        if let Some(journal) = &self.pending {
            journal.check_custody(turn.digest())?;
        }
        Ok(())
    }

    pub fn custody_id(&self) -> Option<&str> {
        self.custody.as_ref().and_then(Turn::digest)
    }

    pub fn recheck_custody(&self) -> Result<()> {
        if let Some(turn) = &self.custody {
            turn.recheck()?;
        }
        Ok(())
    }

    pub fn bind_custody(&self, revision: String) -> Result<String> {
        match self.custody_id() {
            Some(id) => files::fingerprint(&(revision, id)),
            None => Ok(revision),
        }
    }

    pub fn claiming(&self) -> bool {
        self.target.game.spec().custody && self.current.version.is_none() && self.custody_id().is_some()
    }

    pub fn authorize_intent(&self, intent: &Intent) -> Result<()> {
        if !self.target.game.spec().custody || self.current.version.is_some() {
            return Ok(());
        }
        let adopt = matches!(intent, Intent::Migrate { .. });
        let reclaim = matches!(intent, Intent::Reclaim { owner } if owner == "overtone");
        if self.custody_id().is_none() {
            if adopt || reclaim {
                return Err(Error::HandoffRequired);
            }
        } else if self.target.placement != Placement::GameLocal || !(adopt || reclaim || matches!(intent, Intent::Install { .. })) {
            return Err(Error::Blocked);
        }
        Ok(())
    }

    pub fn check_claim(&self, dir: &Dir, intent: &Intent, seen: &mut Observation, release: Option<&crate::Release>) -> Result<()> {
        if !self.claiming() {
            if self.target.game.spec().custody && matches!(intent, Intent::Delegate { .. })
                && [Slot::Dxgi, Slot::D3d12, Slot::Startup].iter().any(|slot| seen.files.contains_key(slot)) {
                return Err(Error::HandoffRequired);
            }
            return Ok(());
        }
        let custody = self.custody.as_ref().and_then(|turn| turn.release.as_ref()).ok_or(Error::OwnershipUnknown)?;
        let adopt = matches!(intent, Intent::Migrate { .. });
        let backup = kept(dir)?;
        let mut actual = seen.inventory();
        if let Some(hash) = backup.clone() {
            actual.insert(KEPT, hash);
        }
        if !seen.conflicts.is_empty() || actual.len() != custody.after.len()
            || actual.iter().any(|(name, hash)| custody.after.get(*name) != Some(hash)) {
            return Err(Error::InventoryChanged);
        }
        if adopt {
            seen.compiler_backup = backup;
            let signed = release.ok_or(Error::Blocked)?;
            if !matches!(intent, Intent::Migrate { addons, .. } if addons.is_empty())
                || Slot::all(self.target.game).iter().any(|&slot| signed.artifact(slot)
                    .is_none_or(|a| seen.files.get(&slot) != Some(&a.sha256))) {
                return Err(Error::InventoryChanged);
            }
        } else if actual.keys().any(|name| !matches!(*name, "dxcompiler.dll" | "overtone.settings.json")) {
            return Err(Error::InventoryChanged);
        }
        Ok(())
    }
}

// The only supported chain content is the game's retained compiler. Never follow a catalog path.
pub(crate) fn kept(dir: &Dir) -> Result<Option<String>> {
    let mut parent = dir.try_clone()?;
    for (depth, name) in ["overtone-chain", "kept", "game", "dxcompiler.dll"].iter().enumerate() {
        if depth > 0 {
            for entry in parent.entries()? {
                if entry?.file_name() != *name {
                    return Err(Error::InventoryChanged);
                }
            }
        }
        if depth == 3 {
            return files::digest(&parent, name);
        }
        parent = match parent.open_dir_nofollow(name) {
            Ok(dir) => dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
    }
    unreachable!()
}
