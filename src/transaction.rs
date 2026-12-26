// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod pending;
pub use pending::PendingDeployment;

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
    /// Last committed game-local layout. Occupied names alone never establish ownership.
    pub layout: Option<crate::RuntimeLayout>,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approval: Option<pending::Approval>,
    token: String,
    started: usize,
    changes: Vec<Change>,
}

impl Installation {
    /// Inventory a registered installation while idle, including unowned files.
    pub fn inspect(&self) -> Result<Inspection> {
        let (_lock, record) = self.access(crate::access::Mode::Read)?;
        let opened = self.opened(&record, true)?;
        let game = record.target.game;
        if record.target.placement == crate::Placement::ManagedExternal {
            return self.inspect_bundle(&record, &opened.dir);
        }
        let scan = if game == Game::Wuwa && record.current.layout.is_some() { Scan::Layout } else { Scan::Active };
        let mut observed = observe(&opened.dir, game, scan)?;
        crate::addons::inspect(&opened.dir, &mut observed, &Intent::Repair, &record.current)?;
        observed.conflicts.retain(|name| !record.current.addons.values().any(|item| {
            item.name() == *name && observed.files.get(&item.location()) == Some(&item.addon.sha256)
        }));
        if game == Game::Wuwa && record.current.layout == Some(crate::RuntimeLayout::Standalone) {
            for slot in [Slot::Dxgi, Slot::Startup] {
                if observed.files.contains_key(&slot) {
                    observed.conflicts.push(slot.name());
                }
            }
        }
        let mut slots: Vec<_> = Slot::all(game).iter().map(|slot| {
            let sha256 = observed.files.get(slot).cloned();
            let entry = record.current.slots.get(slot);
            let drifted = entry.is_some_and(|owned| Some(&owned.digest) != sha256.as_ref());
            Occupant {
                name: slot.name(), sha256, drifted,
                owned: !drifted && entry.is_some_and(|owned| !owned.borrowed),
            }
        }).chain(record.current.addons.values().map(|item| {
            let sha256 = observed.files.get(&item.location()).cloned();
            let drifted = sha256.as_ref() != Some(&item.addon.sha256);
            Occupant { name: item.name(), sha256, drifted, owned: false }
        })).collect();
        if game == Game::Wuwa {
            for slot in crate::addons::EXTRA {
                if !crate::addons::managed(&record.current, slot.name())
                    && let Some(hash) = files::digest(&opened.dir, slot.name())? {
                    slots.push(Occupant { name: slot.name(), sha256: Some(hash), drifted: false, owned: false });
                }
            }
        }
        Ok(Inspection { layout: record.current.selected(game), slots, conflicts: observed.conflicts })
    }

    /// Inspect a fixed set of destinations. Does not stage, repair, reserve or write.
    pub fn plan(&self, intent: Intent) -> Result<Plan> {
        let (_lock, record) = self.access(crate::access::Mode::Review)?;
        Ok(self.preview(&record, intent)?.1)
    }

    fn preview(&self, record: &Record, intent: Intent) -> Result<(Option<Dir>, Plan)> {
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        // Releasing a private selection must work even after the game has been uninstalled.
        if record.target.placement == crate::Placement::ManagedExternal && matches!(intent, Intent::Disable | Intent::Remove) {
            self.store.idle(record.target.game)?;
            let plan = self.bundle_plan(record, None, intent, None, false)?;
            return Ok((None, self.bind_plan(record, plan)?));
        }
        let opened = self.opened(record, matches!(intent, Intent::Remove | Intent::Reclaim { .. }))?;
        let plan = self.inspect_opened(record, intent, &opened, false)?;
        Ok((Some(opened.dir), plan))
    }

    pub(crate) fn inspect_opened(&self, record: &Record, intent: Intent, opened: &Opened, installed: bool) -> Result<Plan> {
        let game = record.target.game;
        let transfer = matches!(intent, Intent::Delegate { .. } | Intent::Reclaim { .. });
        if (record.current.external.is_some() && !transfer) || (transfer && !record.others.is_empty()) {
            return Err(Error::Blocked);
        }
        record.authorize_intent(&intent)?;
        let release = record.desired(&self.store, &intent, installed)?;
        if record.target.placement == crate::Placement::ManagedExternal {
            let plan = self.bundle_plan(record, Some(&opened.dir), intent, release, installed)?;
            return self.bind_plan(record, plan);
        }
        if intent == Intent::Disable {
            return Err(Error::Blocked);
        }
        let explicit = record.current.layout.is_some() || release.as_ref().is_some_and(|r| r.layout.is_some());
        let scan = if game == Game::Wuwa && (explicit || record.claiming()) {
            Scan::Layout
        } else if release.is_some() || transfer {
            Scan::Active
        } else {
            Scan::Passive
        };
        let mut seen = observe(&opened.dir, game, scan)?;
        if game != Game::Example {
            crate::addons::inspect(&opened.dir, &mut seen, &intent, &record.current)?;
            let exact_proxy = [Slot::Dxgi, Slot::D3d12].into_iter().any(|slot| {
                release.as_ref().and_then(|r| r.artifact(slot))
                    .is_some_and(|artifact| seen.files.get(&slot) == Some(&artifact.sha256))
            });
            if !record.claiming() && matches!(intent, Intent::Migrate { .. }) && exact_proxy && !seen.conflicts.contains(&"overtone-chain") {
                seen.compiler_backup = crate::addons::compiler_backup(&opened.dir)?
                    .map(|file| files::transfer(file, io::sink()).map(|pair| pair.0)).transpose()?;
            }
        }
        record.check_claim(&opened.dir, &intent, &mut seen, release.as_ref())?;
        let plan = self.bind_plan(record, plan::build(game, self.id(), intent, &record.current, release.as_ref(), seen)?)?;
        if !installed && !plan.intent.transition() && plan.ready() && !plan.changes.is_empty() {
            let cache = files::directory(&self.store.objects())?;
            for item in &plan.changes {
                if let Some(after) = &item.after {
                    if crate::addons::EXTRA.contains(&item.slot)
                        && plan.changes.iter().any(|c| c.before.as_ref() == Some(after)) {
                        continue;
                    }
                    let artifact = release.as_ref().and_then(|r| r.artifact(item.slot));
                    verify(&cache, after, artifact)?;
                }
            }
        }
        Ok(plan)
    }

    fn bind_plan(&self, record: &Record, mut plan: Plan) -> Result<Plan> {
        plan.bindings = record.bindings(self.id());
        plan.revision = record.bind_custody(plan.revision)?;
        plan.revision = files::fingerprint(&(&plan.revision, &plan.bindings))?;
        if plan.local.is_some() {
            plan.revision = files::fingerprint(&(&plan.revision, &record.target, &record.view, &record.others))?;
        }
        if plan.intent == Intent::Remove && !record.others.is_empty() {
            plan.local = None;
            plan.steps.push(crate::Step {
                name: "profiles".into(), action: crate::Action::Block, reason: Some("shared_installation"),
            });
        }
        Ok(plan)
    }

    /// Recompute under the lock and commit exactly the reviewed revision.
    pub fn apply(&self, intent: Intent, revision: &str) -> Result<Report> {
        self.apply_with_progress(intent, revision, |_| true)
    }

    /// Cancel at file boundaries. Earlier writes are rolled back under the same journal.
    pub fn apply_with_progress(
        &self, intent: Intent, revision: &str, proceed: impl FnMut(crate::Progress<'_>) -> bool,
    ) -> Result<Report> {
        let (_lock, mut record) = self.access(crate::access::Mode::Write)?;
        self.commit(&mut record, intent, revision, false, proceed)
    }

    pub(crate) fn commit(
        &self, record: &mut Record, intent: Intent, revision: &str, starting: bool,
        proceed: impl FnMut(crate::Progress<'_>) -> bool,
    ) -> Result<Report> {
        let (dir, plan) = self.preview(record, intent)?;
        if revision != plan.revision {
            return Err(Error::Stale);
        }
        if !plan.ready() {
            return Err(Error::Blocked);
        }
        if starting {
            crate::profile::check(record)?;
        }
        self.execute(record, dir.as_ref(), plan, proceed)
    }

    fn execute(
        &self, record: &mut Record, dir: Option<&Dir>, plan: Plan,
        mut proceed: impl FnMut(crate::Progress<'_>) -> bool,
    ) -> Result<Report> {
        let mut report = Report {
            generation: plan.next.generation,
            changed: plan.changes.iter().map(|c| c.slot.name().into()).collect(),
        };
        if !plan.changed() {
            return Ok(report);
        }

        if record.target.placement == crate::Placement::ManagedExternal {
            self.publish(record, &plan, &mut report, proceed)?;
            return self.finish(record, plan.revision, plan.next, report);
        }

        let dir = dir.ok_or(Error::Record)?;
        let game = record.target.game;
        let cache = files::directory(&self.store.objects())?;
        if plan.changes.is_empty() {
            self.store.idle(game)?;
        }
        for change in &plan.changes {
            // Layout transitions already verified every preimage against the signed cache under this lock.
            if !plan.intent.transition() && let Some(before) = &change.before
                && files::digest(&cache, before)?.as_ref() != Some(before) {
                self.store.idle(game)?;
                let input = files::required(dir, change.slot.name())?;
                files::cache(&self.store.objects(), input, before, None)?;
            }
        }
        if matches!(plan.intent, Intent::Migrate { .. })
            && let Some(original) = plan.next.slots.get(&Slot::Compiler).and_then(|o| o.original.as_ref())
            && !plan.changes.iter().any(|c| c.slot == Slot::Compiler)
            && files::digest(&cache, original)?.as_ref() != Some(original) {
            self.store.idle(game)?;
            let backup = crate::addons::compiler_backup(dir)?.ok_or(Error::MissingOriginal)?;
            files::cache(&self.store.objects(), backup, original, None)?;
        }
        for (slot, item) in &plan.next.addons {
            if !record.current.addons.contains_key(slot)
                && !plan.changes.iter().any(|c| c.slot == *slot)
                && files::digest(&cache, &item.addon.sha256)?.as_ref() != Some(&item.addon.sha256) {
                self.store.idle(game)?;
                let input = files::required(dir, item.name())?;
                files::cache(&self.store.objects(), input, &item.addon.sha256, None)?;
            }
        }
        // An adoption can commit without writing files. Otherwise recheck after the first callback.
        let recheck_claim = |record: &Record| -> Result<()> {
            let (_, checked) = self.preview(record, plan.intent.clone())?;
            if !checked.ready() || checked.revision != plan.revision {
                return Err(Error::Stale);
            }
            Ok(())
        };
        if record.claiming() && plan.changes.is_empty() {
            recheck_claim(record)?;
            self.store.idle(game)?;
        }
        let approval = pending::Approval::new(self, record, &plan.revision);
        let journal = Journal { approval: Some(approval), token: files::token()?, started: 0, changes: plan.changes };
        let outcome = self.run(game, dir, &cache, &journal, false, |started| {
            let name = journal.changes[started - 1].slot.name();
            if !proceed(crate::Progress { name, completed: started - 1, total: journal.changes.len() }) {
                return Err(Error::Cancelled);
            }
            if started == 1 && record.claiming() {
                recheck_claim(record)?;
            }
            self.store.idle(game)?;
            record.recheck_custody()?;
            record.pending = Some(Journal {
                approval: journal.approval.clone(), started, token: journal.token.clone(), changes: journal.changes.clone(),
            });
            self.save(record)
        }).and_then(|()| {
            record.recheck_custody()?;
            if let Some(local) = &plan.local {
                let opened = self.opened(record, plan.intent == Intent::Remove)?;
                let found = observe(&opened.dir, game, Scan::Layout)?;
                if !found.conflicts.is_empty() || found.inventory() != local.after.files
                    || record.claiming() && crate::custody::kept(&opened.dir)?.is_some() {
                    return Err(Error::Stale);
                }
                self.store.idle(game)?;
            }
            Ok(())
        });
        if let Err(failure) = outcome {
            if record.pending.is_some() && self.undo(record, dir, &cache).is_err() {
                return Err(Error::RecoveryRequired);
            }
            return Err(failure);
        }

        self.finish(record, plan.revision, plan.next, report)
    }

    fn finish(&self, record: &mut Record, revision: String, next: plan::Receipt, report: Report) -> Result<Report> {
        // Replacing a single record commits the receipt and clears the undo log together.
        record.last_revision = Some(revision);
        record.format = if next.layout.is_some() { 2 } else { 1 };
        record.handoff = next.version.as_ref().and_then(|_| record.custody_id().map(String::from));
        record.current = next;
        record.pending = None;
        self.save(record).map_err(|_| Error::RecoveryRequired)?;
        Ok(report)
    }

    fn undo(&self, record: &mut Record, dir: &Dir, cache: &Dir) -> Result<()> {
        let journal = record.pending.as_ref().ok_or(Error::Record)?;
        self.run(record.target.game, dir, cache, journal, true, |_| Ok(()))?;
        record.pending = None;
        self.save(record)
    }

    fn run(&self, game: Game, dir: &Dir, cache: &Dir, journal: &Journal, undo: bool, mut mark: impl FnMut(usize) -> Result<()>) -> Result<()> {
        if journal.started > journal.changes.len() || !files::valid(&journal.token, 48) || journal.changes.len() > Slot::all(game).len() + crate::addons::EXTRA.len() {
            return Err(Error::Record);
        }
        let temp = format!(".backline-{}.tmp", journal.token);
        let count = if undo { journal.started } else { journal.changes.len() };
        for i in 0..count {
            let item = &journal.changes[if undo { count - 1 - i } else { i }];
            if !(Slot::all(game).contains(&item.slot)
                || game == Game::Wuwa && crate::addons::EXTRA.contains(&item.slot)) {
                return Err(Error::Record);
            }
            let name = item.slot.name();
            let (before, after) = if undo { (&item.after, &item.before) } else { (&item.before, &item.after) };
            self.store.idle(game)?;
            scan_directory(dir, game, false)?;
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
            #[cfg(test)]
            crate::one_way::checkpoint(i, "marked");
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
                #[cfg(test)]
                crate::one_way::checkpoint(i, "temporary");
                self.store.idle(game)?;
                scan_directory(dir, game, false)?;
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
            #[cfg(test)]
            crate::one_way::checkpoint(i, "synced");
        }
        Ok(())
    }
}

pub(crate) fn verify(cache: &Dir, hash: &str, artifact: Option<&crate::Artifact>) -> Result<()> {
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

pub(crate) const CHAINS: [&str; 3] = ["overtone-chain", "dxgi.reshade.dll", "d3d12.reshade.dll"];

fn addons() -> impl Iterator<Item = &'static str> {
    std::iter::once("d3d11.dll").chain(CHAINS)
}

enum Scan {
    Passive,
    Active,
    Layout,
}

fn observe(dir: &Dir, game: Game, scan: Scan) -> Result<Observation> {
    let conflicts = scan_directory(dir, game, matches!(scan, Scan::Layout))?;
    let mut seen = Observation { conflicts, ..Observation::default() };
    for &slot in Slot::all(game) {
        if let Some((digest, size)) = files::content(dir, slot.name())? {
            seen.sizes.insert(slot, size);
            seen.files.insert(slot, digest);
        }
    }
    if game != Game::Example && matches!(scan, Scan::Active) {
        // Unreviewed legacy chains can activate extra code even when both slots are free.
        for name in addons() {
            match dir.symlink_metadata(name) {
                Ok(_) if name == "overtone-chain" && crate::addons::inactive_chain(dir)? => {}
                Ok(_) => seen.conflicts.push(name),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
    }
    Ok(seen)
}

fn scan_directory(dir: &Dir, game: Game, graphics: bool) -> Result<Vec<&'static str>> {
    let mut conflicts = Vec::new();
    for entry in dir.entries()? {
        let os = entry?.file_name();
        let Some(name) = os.to_str() else { continue };
        let normalized = name.trim_end_matches([' ', '.']);
        let reserved = Slot::all(game).iter().chain(&crate::addons::EXTRA).map(|s| s.name()).chain(addons());
        if reserved.into_iter().any(|slot| name != slot && normalized.eq_ignore_ascii_case(slot)) {
            return Err(Error::UnsafePath(name.into()));
        }
        if graphics && let Some(slot) = crate::graphics::occupant(dir, name)?
            && !Slot::all(game).iter().any(|s| s.name() == slot) {
            conflicts.push(slot);
        }
    }
    conflicts.sort_unstable();
    conflicts.dedup();
    Ok(conflicts)
}

#[cfg(test)]
mod tests;
