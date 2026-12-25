// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;

use cap_std::fs::{Dir, OpenOptions};
use serde::{Deserialize, Serialize};

use crate::catalog::Opened;
use crate::plan::{self, Change, Observation};
use crate::release::Slot;
use crate::store::Record;
use crate::{Error, Game, Installation, Intent, Plan, Result, files};

/// Evidence from fixed deployment slots. Inspection does not need a release index.
#[derive(Debug, Serialize)]
pub struct Inspection {
    /// One row per occupied or missing managed destination.
    pub slots: Vec<Occupant>,
    /// Legacy files or add-on layouts requiring review.
    pub conflicts: Vec<&'static str>,
}

/// What the deployed bytes and the local ownership record establish.
#[derive(Debug, Serialize)]
pub struct Occupant {
    /// Fixed destination basename.
    pub name: &'static str,
    /// Fingerprint of the current file, if present.
    pub sha256: Option<String>,
    /// True only when the file is unchanged and recorded as created by Backline.
    pub owned: bool,
    /// True for a missing or changed previously recorded file.
    pub drifted: bool,
}

/// Committed state, including the files changed by this operation.
#[derive(Clone, Debug, Serialize)]
pub struct Report {
    /// Receipt generation after this operation.
    pub generation: u64,
    /// Changed slots in execution order.
    pub changed: Vec<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct Journal {
    token: String,
    started: usize,
    changes: Vec<Change>,
}

impl Installation {
    /// Inventory a registered installation while idle, including unowned files.
    pub fn inspect(&self) -> Result<Inspection> {
        let _lock = self.store.lock()?;
        let record = self.record()?;
        let opened = self.opened(&record, true)?;
        let game = record.target.game;
        let observed = observe(&opened.dir, game, true)?;
        let slots = Slot::all(game).iter().map(|slot| {
            let sha256 = observed.files.get(slot).cloned();
            let entry = record.current.slots.get(slot);
            let drifted = entry.is_some_and(|owned| Some(&owned.digest) != sha256.as_ref());
            Occupant {
                name: slot.name(), sha256, drifted,
                owned: !drifted && entry.is_some_and(|owned| !owned.borrowed),
            }
        }).collect();
        Ok(Inspection { slots, conflicts: observed.conflicts })
    }

    /// Inspect a fixed set of destinations. Does not stage, repair, reserve or write.
    pub fn plan(&self, intent: Intent) -> Result<Plan> {
        let _lock = self.store.lock()?;
        Ok(self.preview(&self.record()?, intent)?.1)
    }

    pub(crate) fn preview(&self, record: &Record, intent: Intent) -> Result<(Opened, Plan)> {
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        let opened = self.opened(record, intent == Intent::Remove)?;
        let plan = self.inspect_opened(record, intent, &opened, false)?;
        Ok((opened, plan))
    }

    pub(crate) fn inspect_opened(&self, record: &Record, intent: Intent, opened: &Opened, installed: bool) -> Result<Plan> {
        let game = record.target.game;
        let release = match &intent {
            Intent::Ensure { release } => Some(self.store.release(game, release, false)?),
            Intent::Repair => {
                let version = record.current.version.as_ref().ok_or(Error::Setup("nothing to repair"))?;
                Some(self.store.release(game, version, installed)?)
            }
            Intent::Remove => None,
        };
        let seen = observe(&opened.dir, game, release.is_some())?;
        let plan = plan::build(game, self.id(), intent, &record.current, release.as_ref(), seen)?;
        if !installed && plan.ready() && !plan.changes.is_empty() {
            let cache = files::directory(&self.store.objects())?;
            for item in &plan.changes {
                if let Some(after) = &item.after {
                    let artifact = release.as_ref().and_then(|r| r.artifact(item.slot));
                    verify(&cache, after, artifact)?;
                }
            }
        }
        Ok(plan)
    }

    /// Recompute under the lock and commit exactly the reviewed revision.
    pub fn apply(&self, intent: Intent, revision: &str) -> Result<Report> {
        let _lock = self.store.lock()?;
        self.commit(&mut self.record()?, intent, revision)
    }

    pub(crate) fn commit(&self, record: &mut Record, intent: Intent, revision: &str) -> Result<Report> {
        let (opened, plan) = self.preview(record, intent)?;
        if revision != plan.revision {
            return Err(Error::Stale);
        }
        if !plan.ready() {
            return Err(Error::Blocked);
        }
        self.execute(record, &opened.dir, plan)
    }

    fn execute(&self, record: &mut Record, dir: &Dir, plan: Plan) -> Result<Report> {
        let report = Report {
            generation: plan.next.generation,
            changed: plan.changes.iter().map(|c| c.slot.name().into()).collect(),
        };
        if !plan.changed() {
            return Ok(report);
        }

        let game = record.target.game;
        let cache = files::directory(&self.store.objects())?;
        if plan.changes.is_empty() {
            self.store.idle(game)?;
        }
        for change in &plan.changes {
            if let Some(before) = &change.before
                && files::digest(&cache, before)?.as_ref() != Some(before) {
                self.store.idle(game)?;
                let input = files::required(dir, change.slot.name())?;
                files::cache(&self.store.objects(), input, before, None)?;
            }
        }
        let journal = Journal { token: files::token()?, started: 0, changes: plan.changes };
        let outcome = self.run(game, dir, &cache, &journal, false, |started| {
            record.pending = Some(Journal { started, token: journal.token.clone(), changes: journal.changes.clone() });
            self.save(record)
        });
        if let Err(failure) = outcome {
            if record.pending.is_some() && self.undo(record, dir, &cache).is_err() {
                return Err(Error::RecoveryRequired);
            }
            return Err(failure);
        }

        // Replacing a single record commits the receipt and clears the undo log together.
        record.current = plan.next;
        record.pending = None;
        self.save(record).map_err(|_| Error::RecoveryRequired)?;
        Ok(report)
    }

    /// Roll back an interrupted commit. Repeated recovery after success is a no-op.
    pub fn recover(&self) -> Result<()> {
        let _lock = self.store.lock()?;
        let mut record = self.record()?;
        if record.pending.is_none() {
            return Ok(());
        }
        let opened = self.opened(&record, true)?;
        let cache = files::directory(&self.store.objects())?;
        self.undo(&mut record, &opened.dir, &cache)
    }

    fn undo(&self, record: &mut Record, dir: &Dir, cache: &Dir) -> Result<()> {
        let journal = record.pending.as_ref().ok_or(Error::Record)?;
        self.run(record.target.game, dir, cache, journal, true, |_| Ok(()))?;
        record.pending = None;
        self.save(record)
    }

    fn run(&self, game: Game, dir: &Dir, cache: &Dir, journal: &Journal, undo: bool, mut mark: impl FnMut(usize) -> Result<()>) -> Result<()> {
        if journal.started > journal.changes.len() || !files::valid(&journal.token, 48) || journal.changes.len() > Slot::all(game).len() {
            return Err(Error::Record);
        }
        let temp = format!(".backline-{}.tmp", journal.token);
        let count = if undo { journal.started } else { journal.changes.len() };
        for i in 0..count {
            let item = &journal.changes[if undo { count - 1 - i } else { i }];
            if !Slot::all(game).contains(&item.slot) {
                return Err(Error::Record);
            }
            let name = item.slot.name();
            let (before, after) = if undo { (&item.after, &item.before) } else { (&item.before, &item.after) };
            self.store.idle(game)?;
            check_aliases(dir, game)?;
            if undo && files::open(dir, &temp)?.is_some() {
                dir.remove_file(&temp)?;
            }
            let found = files::digest(dir, name)?;
            if undo && found == *after {
                continue;
            }
            if found != *before {
                return Err(Error::Stale);
            }
            mark(i + 1)?;
            if let Some(hash) = after {
                if !files::valid(hash, 64) {
                    return Err(Error::Record);
                }
                let source = files::required(cache, hash)?;
                let mut out = dir.open_with(&temp, OpenOptions::new().create_new(true).write(true))?;
                if files::transfer(source, &mut out)?.0 != *hash {
                    return Err(Error::Release("object changed during deployment"));
                }
                out.sync_all()?;
                drop(out);
                self.store.idle(game)?;
                check_aliases(dir, game)?;
                if files::digest(dir, name)? != *before {
                    return Err(Error::Stale);
                }
                dir.rename(&temp, dir, name)?;
            } else {
                if files::digest(dir, name)? != *before {
                    return Err(Error::Stale);
                }
                self.store.idle(game)?;
                dir.remove_file(name)?;
            }
            files::sync(dir)?;
        }
        Ok(())
    }
}

fn verify(cache: &Dir, hash: &str, artifact: Option<&crate::Artifact>) -> Result<()> {
    if !files::valid(hash, 64) {
        return Err(Error::Record);
    }
    let failure = || match artifact {
        None => Error::MissingOriginal,
        Some(_) => Error::Release("missing or damaged staged file"),
    };
    let (found, size) = files::content(cache, hash)?.ok_or_else(failure)?;
    if found != hash {
        return Err(failure());
    }
    if let Some(item) = artifact {
        item.check_size(size)?;
    }
    Ok(())
}

const ADDONS: [&str; 4] = ["d3d11.dll", "overtone-chain", "dxgi.reshade.dll", "d3d12.reshade.dll"];

fn observe(dir: &Dir, game: Game, activation: bool) -> Result<Observation> {
    check_aliases(dir, game)?;
    let mut seen = Observation::default();
    for &slot in Slot::all(game) {
        if let Some((digest, size)) = files::content(dir, slot.name())? {
            seen.sizes.insert(slot, size);
            seen.files.insert(slot, digest);
        }
    }
    if game != Game::Example && activation {
        // Unreviewed legacy chains can activate extra code even when both slots are free.
        for name in ADDONS {
            match dir.symlink_metadata(name) {
                Ok(_) => seen.conflicts.push(name),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(seen)
}

fn check_aliases(dir: &Dir, game: Game) -> Result<()> {
    for entry in dir.entries()? {
        let os = entry?.file_name();
        let Some(name) = os.to_str() else { continue };
        let normalized = name.trim_end_matches([' ', '.']);
        let reserved = Slot::all(game).iter().map(|s| s.name()).chain(ADDONS);
        if reserved.into_iter().any(|slot| name != slot && normalized.eq_ignore_ascii_case(slot)) {
            return Err(Error::UnsafePath(name.into()));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
