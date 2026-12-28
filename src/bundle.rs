// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Immutable, shared runtime directories. Only the installation receipt selects one.
mod collection;

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;

use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
use serde::{Deserialize, Serialize};

use crate::catalog::Slot;
use crate::plan::{Ownership, Receipt};
use crate::store::Record;
use crate::{Action, Deployment, Error, Game, Installation, Intent, Placement, Plan, Progress};
use crate::{Release, Report, Result, Step, files};

pub use collection::Collection;

pub(crate) const MANIFEST: &str = "manifest.json";

/// A committed private runtime, shared by every binding of the installation.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Runtime {
    /// Opaque identity of this immutable copy.
    pub id: String,
    /// Index sequence at publication.
    pub sequence: u64,
    /// Disabled copies remain pinned but cannot authorize a launch.
    pub enabled: bool,
}

impl Record {
    pub(crate) fn validate_placement(&self) -> Result<()> {
        let placement = self.target.placement;
        let receipt = &self.current;
        let managed = placement == Placement::ManagedExternal;
        if self.others.iter().any(|b| b.target.placement != placement)
            || receipt.runtime.as_ref().is_some_and(|r| !managed || !files::valid_digest(&r.id))
            || managed && (self.pending.is_some()
                || receipt.version.is_some() != receipt.runtime.is_some()
                || receipt.runtime.is_none() != receipt.slots.is_empty()) {
            return Err(Error::Record);
        }
        Ok(())
    }
}

// Written before the first copy. Also identifies interrupted publications for collection.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    game: Game,
    manifest: String,
    files: BTreeMap<Slot, String>,
    replacement: Option<String>,
}

impl Inventory {
    fn new(game: Game, release: &Release) -> Result<Self> {
        Ok(Self {
            game, manifest: files::fingerprint(release)?, replacement: None,
            files: release.artifacts().iter().map(|a| (a.slot, a.sha256.clone())).collect(),
        })
    }

    fn entries(&self) -> impl Iterator<Item = (&'static str, &String)> {
        self.files.iter().map(|(slot, digest)| (slot.name(), digest))
            .chain(std::iter::once((MANIFEST, &self.manifest)))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Selection {
    pub release: Release,
    inventory: Inventory,
    publish: bool,
}

impl Selection {
    pub fn manifest_hash(&self) -> &str {
        &self.inventory.manifest
    }
}

#[derive(Default, Serialize)]
struct Contents {
    present: BTreeMap<String, String>,
    unexpected: bool,
    partial: Option<String>,
}

impl Contents {
    fn intact(&self, inventory: &Inventory) -> bool {
        !self.unexpected && self.partial.is_none() && inventory.entries().all(|(name, hash)| self.present.get(name) == Some(hash))
    }
}

fn directory(base: &Dir, id: &str) -> Result<Option<Dir>> {
    if !files::valid_digest(id) {
        return Err(Error::Record);
    }
    match base.open_dir_nofollow(format!("runtime-{id}")) {
        Ok(dir) => Ok(Some(dir)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.into()),
    }
}

fn contents(dir: &Dir, inventory: &Inventory, id: &str) -> Result<Contents> {
    let mut result = Contents::default();
    let partial = format!(".backline-{id}.tmp");
    for entry in dir.entries()? {
        let name = entry?.file_name();
        if name == partial.as_str() {
            result.partial = Some(files::digest(dir, &partial)?.ok_or(Error::Stale)?);
            continue;
        }
        let Some((name, _)) = inventory.entries().find(|(expected, _)| name == *expected) else {
            result.unexpected = true;
            continue;
        };
        let digest = files::digest(dir, name)?.ok_or(Error::Stale)?;
        result.present.insert(name.into(), digest);
    }
    Ok(result)
}

impl Deployment {
    pub(crate) fn write_bundle(
        &self, path: &Path, id: &str, release: &Release, mut proceed: impl FnMut(Progress<'_>) -> bool,
    ) -> Result<()> {
        let cache = files::directory(&self.objects())?;
        let dir = files::directory(path)?;
        let temp = format!(".backline-{id}.tmp");
        let total = release.artifacts().len();
        for (completed, item) in release.artifacts().iter().enumerate() {
            if !proceed(Progress { name: &item.destination, completed, total }) {
                return Err(Error::Cancelled);
            }
            let input = files::required(&cache, &item.sha256)?;
            let mut output = files::private_temp(&dir, &temp)?;
            let (digest, size) = files::transfer(input, &mut output)?;
            if digest != item.sha256 || item.size.is_some_and(|s| s != size) {
                return Err(Error::Release("damaged staged artifact"));
            }
            output.sync_all()?;
            drop(output);
            dir.rename(&temp, &dir, &item.destination)?;
        }
        let mut output = files::private_temp(&dir, &temp)?;
        output.write_all(&serde_json::to_vec(release).map_err(|_| Error::Record)?)?;
        output.sync_all()?;
        drop(output);
        dir.rename(&temp, &dir, MANIFEST)?;
        files::sync(&dir)
    }

    fn inventory(&self, id: &str) -> Result<Option<Inventory>> {
        let value: Option<Inventory> = files::record(&self.base, &format!("runtime-{id}.json"))?;
        if let Some(entry) = &value && files::fingerprint(entry)? != id {
            return Err(Error::Record);
        }
        Ok(value)
    }

    fn select(&self, game: Game, old: &Receipt, mut release: Release) -> Result<(Runtime, Selection, Contents)> {
        let current = old.runtime.as_ref().filter(|_| old.version.as_deref() == Some(release.version()));
        let previous = current.map(|r| self.inventory(&r.id)).transpose()?.flatten();
        if let Some(runtime) = current && let Some(entry) = &previous {
            // Keep the original provenance only if the new catalog describes identical bytes and metadata.
            let latest = release.sequence;
            release.sequence = runtime.sequence;
            if files::fingerprint(&release)? != entry.manifest {
                release.sequence = latest;
            }
        }
        let mut inventory = Inventory::new(game, &release)?;
        let (mut id, known) = match (current, previous) {
            (Some(runtime), Some(old)) if old.game == game && old.manifest == inventory.manifest
                && old.files == inventory.files => (runtime.id.clone(), true),
            _ => {
                let key = files::fingerprint(&inventory)?;
                let known = self.inventory(&key)?.is_some();
                (key, known)
            }
        };
        let existing = directory(&files::directory(&self.base)?, &id)?;
        let observed = existing.as_ref().map(|dir| contents(dir, &inventory, &id)).transpose()?.unwrap_or_default();
        let publish = !observed.intact(&inventory) || !known;
        if publish && (existing.is_some() || known || current.is_some_and(|r| r.id == id)) {
            // Never replace a directory, even when another registration pins a damaged copy.
            inventory.replacement = Some(files::token()?);
            id = files::fingerprint(&inventory)?;
        }
        let runtime = Runtime { id, sequence: release.sequence, enabled: true };
        Ok((runtime, Selection { release, inventory, publish }, observed))
    }
}

impl Installation {
    pub(crate) fn bundle_plan(
        &self, record: &Record, dir: Option<&Dir>, intent: Intent, release: Option<Release>, installed: bool,
    ) -> Result<Plan> {
        let game = record.target.game;
        let old = &record.current;
        let mut next = old.clone();
        let mut steps = Vec::new();
        let mut bundle = None;
        let mut seen = Contents::default();
        match (&intent, release) {
            (Intent::Remove, _) => next = Receipt { generation: old.generation, ..Receipt::default() },
            (Intent::Disable, _) => next.runtime.as_mut().ok_or(Error::Blocked)?.enabled = false,
            (Intent::Ensure { .. } | Intent::Repair, Some(release)) => {
                for name in crate::graphics::occupants(dir.ok_or(Error::Record)?)? {
                    steps.push(Step { name: name.into(), action: Action::Block, reason: Some("graphics_occupant") });
                }
                if installed && !steps.is_empty() {
                    return Err(Error::Blocked);
                }
                let (mut runtime, selection, observed) = self.store.select(game, old, release)?;
                seen = observed;
                if intent == Intent::Repair {
                    runtime.enabled = old.runtime.as_ref().ok_or(Error::Record)?.enabled;
                }
                if selection.publish && !installed && steps.is_empty() {
                    let cache = files::directory(&self.store.objects())?;
                    for item in selection.release.artifacts() {
                        crate::cache::verify(&cache, &item.sha256, Some(item))?;
                    }
                }
                if selection.publish {
                    steps.push(Step { name: "runtime".into(), action: Action::Create, reason: None });
                }
                next.slots = selection.inventory.files.iter().map(|(&slot, hash)| {
                    (slot, Ownership { digest: hash.clone(), borrowed: false, original: None })
                }).collect();
                next.version = Some(selection.release.version.clone());
                next.runtime = Some(runtime);
                bundle = Some(selection);
            }
            _ => return Err(Error::Blocked),
        }
        let action = if next == *old {
            Action::Keep
        } else {
            next.generation = old.generation.checked_add(1).ok_or(Error::Record)?;
            Action::Select
        };
        steps.push(Step { name: "selection".into(), action, reason: None });
        let release = bundle.as_ref().map(|b| &b.release);
        // The leading 1 identifies the managed bundle revision format. Changing it invalidates saved approvals.
        let revision = files::fingerprint(&(1, self.id(), &intent, old, release, seen, &steps))?;
        Ok(Plan {
            layout: None, local: None,
            bindings: Vec::new(), original_compiler: None, steps, revision, intent, bundle,
            generation: old.generation, changes: Vec::new(), next,
        })
    }

    pub(crate) fn publish(
        &self, record: &Record, plan: &Plan, report: &mut Report, proceed: impl FnMut(Progress<'_>) -> bool,
    ) -> Result<()> {
        if let Some(bundle) = &plan.bundle && bundle.publish {
            let id = &plan.next.runtime.as_ref().ok_or(Error::Record)?.id;
            let name = format!("runtime-{id}");
            let path = self.store.base.join(&name);
            if self.store.inventory(id)?.is_some() || path.try_exists()? {
                return Err(Error::Stale);
            }
            files::save(&self.store.base, &format!("{name}.json"), &bundle.inventory)?;
            std::fs::create_dir(&path)?;
            self.store.write_bundle(&path, id, &bundle.release, proceed)?;
            report.changed.extend(bundle.inventory.entries().map(|(name, _)| name.to_owned()));
        }
        self.store.idle(record.target.game)
    }

    pub(crate) fn inspect_bundle(&self, record: &Record, game: &Dir) -> Result<crate::Inspection> {
        let mut conflicts = crate::graphics::occupants(game)?;
        let mut slots = Vec::new();
        if let Some(runtime) = &record.current.runtime {
            let inventory = self.store.inventory(&runtime.id)?.ok_or(Error::Record)?;
            let dir = directory(&files::directory(&self.store.base)?, &runtime.id)?;
            let mut observed = dir.as_ref().map(|d| contents(d, &inventory, &runtime.id)).transpose()?.unwrap_or_default();
            if observed.unexpected || observed.partial.is_some() {
                conflicts.push("unexpected_runtime_entry");
            }
            for (name, hash) in inventory.entries() {
                let sha256 = observed.present.remove(name);
                let drifted = sha256.as_ref() != Some(hash);
                slots.push(crate::Occupant { name, sha256, drifted, owned: !drifted });
            }
        }
        Ok(crate::Inspection { layout: None, slots, conflicts })
    }
}

#[test]
fn refreshed_release_preserves_provenance_only_for_an_identical_manifest() {
    let scratch = tempfile::tempdir().unwrap();
    let store = Deployment::open(scratch.path()).unwrap();
    let mut release = Release::example("demo-1").unwrap();
    release.sequence = 4;
    let inventory = Inventory::new(Game::Example, &release).unwrap();
    let id = files::fingerprint(&inventory).unwrap();
    files::save(&store.base, &format!("runtime-{id}.json"), &inventory).unwrap();
    let receipt = Receipt {
        version: Some(release.version.clone()),
        runtime: Some(Runtime { id, sequence: 4, enabled: true }),
        ..Receipt::default()
    };
    release.sequence = 5;
    let select = |release| store.select(Game::Example, &receipt, release).unwrap().1.release;
    assert_eq!(select(release.clone()).sequence, 4);
    release.artifacts[0].url = "new-source".into();
    assert_eq!(select(release).sequence, 5);
}
