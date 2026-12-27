// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod pending;
mod scan;
pub use pending::{PendingDeployment, PendingOrigins};

use cap_std::fs::{Dir, OpenOptions};
use serde::{Deserialize, Serialize};

use scan::{Scan, observe, scan_directory};

use crate::cache::verify;
use crate::catalog::Opened;
use crate::plan::{self, Change, Observation};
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
#[serde(deny_unknown_fields)]
pub(crate) struct Journal {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    approval: Option<pending::Approval>,
    token: String,
    started: usize,
    changes: Vec<Change>,
}

impl Journal {
    // Check both directions before touching even the first temporary file or undo destination.
    fn validate(&self, game: Game) -> Result<()> {
        if self.started > self.changes.len() || !files::valid(&self.token, 48)
            || self.changes.len() > game.slots().len()
            || self.changes.iter().any(|change| !game.runtime_slot(change.slot)
                || change.before.iter().chain(&change.after).any(|hash| !files::valid(hash, 64))) {
            return Err(Error::Record);
        }
        Ok(())
    }
}

/// A game-local inspection and plan from one locked file inventory.
#[derive(Debug, Serialize)]
pub struct DeploymentReview {
    /// Occupants at the time of review, including unowned files.
    pub inspection: Inspection,
    /// Proposed changes. Check readiness and revalidate the revision at apply.
    pub plan: Plan,
}

impl Inspection {
    fn local(record: &Record, observed: &Observation) -> Self {
        let game = record.target.game;
        let mut conflicts = observed.conflicts.clone();
        if game.spec().extended_graphics {
            for &slot in game.slots() {
                if !game.runtime_slot(slot) && observed.files.contains_key(&slot) {
                    conflicts.push(slot.name());
                }
            }
        }
        let mut slots: Vec<_> = game.slots().iter().map(|slot| {
            let sha256 = observed.files.get(slot).cloned();
            let entry = record.current.slots.get(slot);
            let drifted = entry.is_some_and(|owned| Some(&owned.digest) != sha256.as_ref());
            Occupant {
                name: slot.name(), sha256, drifted,
                owned: !drifted && entry.is_some_and(|owned| !owned.borrowed),
            }
        }).collect();
        for slot in game.spec().tool_slots {
            if let Some(hash) = observed.files.get(slot) {
                slots.push(Occupant { name: slot.name(), sha256: Some(hash.clone()), drifted: false, owned: false });
            }
        }
        Self { layout: record.current.selected(game), slots, conflicts }
    }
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
        let seen = observe(&opened.dir, game, Scan::active(game))?;
        Ok(Inspection::local(&record, &seen))
    }

    /// Review one game-local operation. Managed external selections use separate bundle inspection.
    /// The lock ends on return. Apply always reopens the target and checks the approved revision.
    pub fn review(&self, intent: Intent) -> Result<DeploymentReview> {
        let (_lock, record) = self.access(crate::access::Mode::Review)?;
        record.require_settled()?;
        if record.target.placement != crate::Placement::GameLocal {
            return Err(Error::Blocked);
        }
        let opened = self.opened(&record, intent == Intent::Remove)?;
        let game = record.target.game;
        let mut seen = observe(&opened.dir, game, Scan::active(game))?;
        let inspection = Inspection::local(&record, &seen);
        // Keep activation-only findings visible without blocking passive removal.
        if matches!(Scan::for_plan(&record, &intent), Scan::Passive) {
            seen.conflicts.clear();
        }
        let plan = self.local_plan(&record, intent, false, seen)?;
        Ok(DeploymentReview { inspection, plan })
    }

    /// Inspect a fixed set of destinations. Does not stage, repair, reserve or write.
    pub fn plan(&self, intent: Intent) -> Result<Plan> {
        let (_lock, record) = self.access(crate::access::Mode::Review)?;
        Ok(self.preview(&record, intent)?.1)
    }

    fn preview(&self, record: &Record, intent: Intent) -> Result<(Option<Dir>, Plan)> {
        record.require_settled()?;
        // Releasing a private selection must work even after the game has been uninstalled.
        if record.target.placement == crate::Placement::ManagedExternal && matches!(intent, Intent::Disable | Intent::Remove) {
            self.store.idle(record.target.game)?;
            let plan = self.bundle_plan(record, None, intent, None, false)?;
            return Ok((None, self.bind_plan(record, plan)?));
        }
        let opened = self.opened(record, intent == Intent::Remove)?;
        let plan = self.inspect_opened(record, intent, &opened, false)?;
        Ok((Some(opened.dir), plan))
    }

    pub(crate) fn inspect_opened(&self, record: &Record, intent: Intent, opened: &Opened, installed: bool) -> Result<Plan> {
        if record.target.placement == crate::Placement::ManagedExternal {
            let release = record.desired(&self.store, &intent, installed)?;
            let plan = self.bundle_plan(record, Some(&opened.dir), intent, release, installed)?;
            return self.bind_plan(record, plan);
        }
        let seen = observe(&opened.dir, record.target.game, Scan::for_plan(record, &intent))?;
        self.local_plan(record, intent, installed, seen)
    }

    fn local_plan(&self, record: &Record, intent: Intent, installed: bool, seen: Observation) -> Result<Plan> {
        if intent == Intent::Disable {
            return Err(Error::Blocked);
        }
        let game = record.target.game;
        let development = match &intent {
            Intent::SelectDevelopment { build } => Some(build),
            Intent::Repair => record.current.development.as_ref(),
            _ => None,
        };
        let signed;
        let release = if let Some(id) = development {
            let build = self.store.build_for(game, id)?;
            if record.current.development.as_ref() == Some(id) {
                crate::layout::exact(build.artifacts(), &record.current.slots)?;
            }
            Some(plan::Payload::Development(build))
        } else {
            signed = record.desired(&self.store, &intent, installed)?;
            signed.as_ref().map(plan::Payload::Signed)
        };
        let mut plan = self.bind_plan(record, plan::build(game, self.id(), intent, &record.current, release, seen)?)?;
        if plan.next.development.is_some() {
            let floor = self.store.source(game).development_floor()?;
            plan.revision = files::fingerprint(&("development-v1", &plan.revision, floor))?;
        }
        if (plan.next.development.is_some() || matches!(plan.intent, Intent::ReturnToSigned { .. }))
            && let Some(hash) = record.current.slots.get(&crate::catalog::Slot::Compiler).and_then(|o| o.original.as_ref()) {
            verify(&files::directory(&self.store.objects())?, hash, None)?;
        }
        if !installed && plan.ready() && !plan.changes.is_empty() {
            let cache = files::directory(&self.store.objects())?;
            for item in &plan.changes {
                if let Some(after) = &item.after {
                    let artifact = release.and_then(|r| r.artifact(item.slot));
                    verify(&cache, after, artifact)?;
                }
            }
        }
        Ok(plan)
    }

    fn bind_plan(&self, record: &Record, mut plan: Plan) -> Result<Plan> {
        plan.bindings = record.bindings(self.id());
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
            if let Some(before) = &change.before
                && files::digest(&cache, before)?.as_ref() != Some(before) {
                self.store.idle(game)?;
                let input = files::required(dir, change.slot.name())?;
                files::cache(&self.store.objects(), input, before, None)?;
            }
        }
        // The host can revoke a selection during a progress callback. Undo never needs that authority.
        let check_selection = || -> Result<()> {
            if let Some(id) = &plan.next.development {
                self.store.build_for(game, id)?;
            }
            Ok(())
        };
        let approval = pending::Approval::new(self, &plan);
        let journal = Journal { approval: Some(approval), token: files::token()?, started: 0, changes: plan.changes };
        let outcome = self.run(game, dir, &cache, &journal, false, |started| {
            let name = journal.changes[started - 1].slot.name();
            if !proceed(crate::Progress { name, completed: started - 1, total: journal.changes.len() }) {
                return Err(Error::Cancelled);
            }
            check_selection()?;
            self.store.idle(game)?;
            record.pending = Some(Journal {
                approval: journal.approval.clone(), started, token: journal.token.clone(), changes: journal.changes.clone(),
            });
            self.save(record)
        }).and_then(|()| {
            if !game.is_example() {
                let local = plan.local.as_ref().ok_or(Error::Record)?;
                let opened = self.opened(record, plan.intent == Intent::Remove)?;
                let found = observe(&opened.dir, game, Scan::for_plan(record, &plan.intent))?;
                if !found.conflicts.is_empty() || found.inventory() != local.after.files {
                    return Err(Error::Stale);
                }
                self.store.idle(game)?;
            }
            check_selection()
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
        record.format = if next.development.is_some() { 3 } else if next.layout.is_some() { 2 } else { 1 };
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
        journal.validate(game)?;
        let temp = format!(".backline-{}.tmp", journal.token);
        let count = if undo { journal.started } else { journal.changes.len() };
        for i in 0..count {
            let item = &journal.changes[if undo { count - 1 - i } else { i }];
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

#[cfg(test)]
mod tests;
