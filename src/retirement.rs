// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Quarantine keeps the physical key occupied. An alias of a moved directory
//! still sees its receipt, including from Overtone and object collection.

use std::{collections::BTreeMap, io, path::PathBuf};

use cap_fs_ext::MetadataExt;
use serde::{Deserialize, Serialize};

use crate::access::Mode;
use crate::store::Record;
use crate::{Activity, Error, Installation, Placement, Result, RuntimeLayout, Snapshot, files};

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

/// A review of a stale WuWa registration. Retirement never changes game files.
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
    /// Last committed layout.
    pub layout: Option<RuntimeLayout>,
    /// Last committed generation.
    pub generation: u64,
    /// Other deployment owner, if any.
    pub external_owner: Option<String>,
    /// Recorded local slot names and digests.
    pub files: BTreeMap<&'static str, String>,
    /// Borrowed support files left in place.
    pub borrowed: Vec<&'static str>,
    /// Recorded active and parked graphics tools.
    pub addons: Vec<crate::Relocation>,
    /// Release saved for rollback.
    pub rollback_release: Option<String>,
    /// Retained rollback files and digests.
    pub rollback: BTreeMap<&'static str, String>,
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

impl Installation {
    /// Inspect a replaced directory's registration without opening any replacement file.
    pub fn retirement(&self) -> Result<Retirement> {
        let (_locks, record) = self.access(Mode::InspectRetirement)?;
        self.review_retirement(&record)
    }

    fn review_retirement(&self, record: &Record) -> Result<Retirement> {
        if !record.target.game.uses_overtone_custody() || record.target.placement != Placement::GameLocal {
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
                if !files::valid(hash, 64) || files::digest(&cache, hash)?.as_ref() != Some(hash) {
                    unavailable_backups.push(hash.clone());
                }
            }
        }
        for saved in receipt.rollback.iter().flat_map(|r| r.slots.values()) {
            let hash = &saved.digest;
            if files::digest(&cache, hash)?.as_ref() != Some(hash) {
                unavailable_backups.push(hash.clone());
            }
        }
        let revision = files::fingerprint(&("quarantine-v1", self.id(), record, record.custody_id(),
            state, observed_identity, activity, hold, &unavailable_backups))?;
        let ready = state == DirectoryState::Replaced && record.quarantine.is_none() && record.pending.is_none()
            && receipt.external.is_none() && activity == Activity::Idle && unavailable_backups.is_empty();
        let can_reactivate = state == DirectoryState::Original && record.quarantine.is_some()
            && receipt.external.is_none() && record.pending.is_none() && activity == Activity::Idle
            && unavailable_backups.is_empty();
        let rollback = receipt.rollback.iter().flat_map(|saved| &saved.slots)
            .map(|(slot, item)| (slot.name(), item.digest.clone())).collect();
        Ok(Retirement {
            root: record.target.root.clone(), bindings: record.bindings(self.id()),
            directory_identity: record.identity, observed_identity, state,
            generation: receipt.generation, release: receipt.version.clone(), layout: receipt.selected(self.game),
            external_owner: receipt.external.as_ref().map(|x| x.owner.clone()),
            files: receipt.slots.iter().map(|(slot, o)| (slot.name(), o.digest.clone())).collect(),
            borrowed: receipt.slots.iter().filter(|(_, o)| o.borrowed).map(|(slot, _)| slot.name()).collect(),
            addons: receipt.addons.values().cloned().collect(),
            rollback_release: receipt.rollback.as_ref().map(|s| s.version.clone()),
            originals, rollback, unavailable_backups, activity, recovery_required: record.pending.is_some(), can_reactivate,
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
        record.recheck_custody()?;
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
        record.recheck_custody()?;
        record.quarantine = None;
        self.save(&record)
    }
}
