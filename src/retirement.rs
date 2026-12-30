// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quarantine keeps the physical key occupied. An alias of a moved directory
//! still sees its receipt, including from Overtone and object collection.

use std::{collections::BTreeMap, io, path::PathBuf};

use cap_fs_ext::MetadataExt;
use serde::{Deserialize, Serialize};

use crate::access::Mode;
use crate::store::{Record, split_id};
use crate::{Activity, Deployment, Error, Installation, Result, RuntimeLayout, Snapshot, files};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Quarantine {
    pub revision: String,
    pub replacement: [u64; 2],
}

/// Physical evidence at the registered path. Only Replaced allows quarantine.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DirectoryState {
    /// The original directory is present.
    Original,
    /// Another directory is visible on the same volume.
    Replaced,
    /// The directory is absent below a reachable parent on the same volume.
    Missing,
    /// The storage or volume cannot be confirmed.
    Unavailable,
    /// Access was refused, or a link or other ambiguous entry was encountered.
    Inaccessible,
}

/// A review of a stale game-local registration. Retirement never changes game files.
#[derive(Debug, Serialize)]
pub struct Retirement {
    /// Registered game root.
    pub root: PathBuf,
    /// All affected binding IDs.
    pub bindings: Vec<String>,
    /// Original physical client directory.
    pub directory_identity: [u64; 2],
    /// Directory now visible, when measurable.
    pub observed_identity: Option<[u64; 2]>,
    /// Why the selection can or cannot be retired.
    pub state: DirectoryState,
    /// Last committed release.
    pub release: Option<String>,
    /// Active development identity. Mutually exclusive with a signed release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub development: Option<crate::DevelopmentId>,
    /// Last committed layout.
    pub layout: Option<RuntimeLayout>,
    /// Last committed generation.
    pub generation: u64,
    /// Recorded local slot names and digests.
    pub files: BTreeMap<&'static str, String>,
    /// Borrowed support files left in place.
    pub borrowed: Vec<&'static str>,
    /// Displaced originals by slot and digest.
    pub originals: BTreeMap<&'static str, String>,
    /// Missing or damaged backup objects.
    pub unavailable_backups: Vec<String>,
    /// Pending journal, including older journals without approval metadata.
    pub recovery_required: bool,
    /// Current game activity and holds.
    pub activity: Activity,
    /// The committed quarantine approval, if any.
    pub retired_revision: Option<String>,
    /// Whether this review permits quarantine.
    pub ready: bool,
    /// The original folder returned and this quarantine can be lifted by a separate review.
    pub can_reactivate: bool,
    /// Approval of this registration and observed replacement.
    pub revision: String,
}

fn classify(record: &Record) -> (DirectoryState, Option<[u64; 2]>) {
    use DirectoryState::*;
    let root = &record.target.root;
    let path = root.join(record.target.game.directory());
    let probe = || -> Result<[u64; 2]> {
        // Avoid collapsing missing storage, permission denial and a different volume.
        let dir = files::directory(root)?;
        Ok(record.target.game.binaries(dir)?.1)
    };
    match probe() {
        Ok(id) if id == record.identity => (Original, Some(id)),
        Ok(id) if id[0] == record.identity[0] => (Replaced, Some(id)),
        Ok(id) => (Unavailable, Some(id)),
        Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => {
            for parent in path.ancestors().skip(1) {
                match files::directory(parent).and_then(|d| Ok(d.dir_metadata()?)) {
                    Ok(info) if info.dev() == record.identity[0] => return (Missing, None),
                    Err(Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => continue,
                    Err(Error::Io(e)) if e.kind() == io::ErrorKind::PermissionDenied => return (Inaccessible, None),
                    _ => break,
                }
            }
            (Unavailable, None)
        }
        Err(Error::UnsafePath(_)) => (Inaccessible, None),
        Err(Error::Io(e)) if matches!(e.kind(), io::ErrorKind::PermissionDenied | io::ErrorKind::NotADirectory) => {
            (Inaccessible, None)
        }
        Err(_) => (Unavailable, None),
    }
}

impl Deployment {
    /// Drop the registration of a folder that is gone from its disk, or that another folder has replaced: no file
    /// Backline placed is left there. Whether nothing is registered under `id` now. False where the folder stands,
    /// or its disk cannot be asked.
    pub fn forget_gone(&self, id: &str) -> Result<bool> {
        let (key, _) = split_id(id).ok_or(Error::Setup("invalid target ID"))?;
        if Record::load(self, key)?.is_none() {
            return Ok(true);
        }
        let install = self.target(id)?;
        let (_locks, record) = install.access(Mode::Retire)?;
        if !record.target.supports_replacement_review()
            || !matches!(classify(&record).0, DirectoryState::Missing | DirectoryState::Replaced) {
            return Ok(false);
        }
        self.idle(install.game)?;
        install.erase()?;
        Ok(true)
    }
}

impl Installation {
    /// Inspect a replaced directory's registration without opening any replacement file.
    pub fn retirement(&self) -> Result<Retirement> {
        let (_locks, record) = self.access(Mode::InspectRetirement)?;
        self.review_retirement(&record)
    }

    fn review_retirement(&self, record: &Record) -> Result<Retirement> {
        if !record.target.supports_replacement_review() {
            return Err(Error::Blocked);
        }
        let receipt = &record.current;
        let (state, observed_identity) = classify(record);
        let (activity, hold) = self.store.activity(self.game, &Snapshot::capture())?;
        let cache = files::directory(&self.store.objects())?;
        let mut originals = BTreeMap::new();
        let mut unavailable_backups = Vec::new();
        for (slot, owned) in &receipt.slots {
            if let Some(hash) = &owned.original {
                originals.insert(slot.name(), hash.clone());
                if !files::valid_digest(hash) || files::digest(&cache, hash)?.as_ref() != Some(hash) {
                    unavailable_backups.push(hash.clone());
                }
            }
        }
        let revision = files::fingerprint(&("quarantine-v1", self.id(), record,
            state, observed_identity, activity, hold, &unavailable_backups))?;
        let ready = state == DirectoryState::Replaced && record.quarantine.is_none() && record.pending.is_none()
            && activity == Activity::Idle && unavailable_backups.is_empty();
        let can_reactivate = state == DirectoryState::Original && record.quarantine.is_some()
            && record.pending.is_none() && activity == Activity::Idle
            && unavailable_backups.is_empty();
        Ok(Retirement {
            root: record.target.root.clone(), bindings: record.bindings(self.id()),
            directory_identity: record.identity, observed_identity, state,
            generation: receipt.generation, release: receipt.version.clone(),
            development: receipt.development.clone(), layout: receipt.selected(self.game),
            files: receipt.slots.iter().map(|(slot, o)| (slot.name(), o.digest.clone())).collect(),
            borrowed: receipt.slots.iter().filter(|(_, o)| o.borrowed).map(|(slot, _)| slot.name()).collect(),
            originals, unavailable_backups, activity, recovery_required: record.pending.is_some(), can_reactivate,
            retired_revision: record.quarantine.as_ref().map(|q| q.revision.clone()), ready, revision,
        })
    }

    /// Quarantine all bindings atomically, retaining the original key, receipt and cache pins.
    /// Repeating the committed revision after a lost reply is harmless.
    pub fn retire(&self, revision: &str) -> Result<()> {
        let (_locks, mut record) = self.access(Mode::Retire)?;
        if let Some(previous) = &record.quarantine {
            return if previous.revision == revision { Ok(()) } else { Err(Error::Quarantined) };
        }
        let review = self.review_retirement(&record)?;
        if review.revision != revision {
            return Err(Error::Stale);
        }
        if !review.ready {
            return Err(Error::Blocked);
        }
        self.store.idle(self.game)?;
        if classify(&record) != (DirectoryState::Replaced, review.observed_identity) {
            return Err(Error::Stale);
        }
        record.quarantine = Some(Quarantine {
            revision: revision.into(), replacement: review.observed_identity.ok_or(Error::Stale)?,
        });
        self.save(&record)
    }

    /// Reopen a quarantined registration only at its original path and physical identity.
    /// No game file changes. Inspect the files separately before deployment or a start.
    pub fn reactivate(&self, revision: &str) -> Result<()> {
        let (_locks, mut record) = self.access(Mode::Retire)?;
        let review = self.review_retirement(&record)?;
        if review.revision != revision {
            return Err(Error::Stale);
        }
        if !review.can_reactivate {
            return Err(Error::Blocked);
        }
        self.opened(&record, false)?;
        record.quarantine = None;
        self.save(&record)
    }
}
