// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Resolve only the physical key before taking the cross-program lock. Repeat the
//! entire selection under the registry lock and publish at most one registration.

use std::fs::File;

use serde::Serialize;

use crate::catalog::Opened;
use crate::custody::Turn;
use crate::plan::Receipt;
use crate::store::Record;
use crate::{Deployment, Error, Installation, Result, Target, files};

/// Registering a replacement is a separate approval from retiring the previous identity.
#[derive(Debug, Serialize)]
pub struct RegistrationPlan {
    /// Physical client directory being selected.
    pub directory_identity: [u64; 2],
    /// Quarantined bindings previously selected at the same location.
    pub prior_bindings: Vec<String>,
    /// Approval for these exact paths, views, identities and prior registrations.
    pub revision: String,
}

struct Selection {
    turn: Option<Turn>,
    _registry: File,
    key: String,
    opened: Opened,
    prior: Option<Record>,
    review: RegistrationPlan,
}

impl Deployment {
    /// Bind one physical destination. Re-registering an identical selection is idempotent.
    pub fn register(&self, target: Target) -> Result<Installation> {
        self.bind(target, None)
    }

    /// Preview the new identity and earlier quarantined registrations. Writes no receipt.
    pub fn review_registration(&self, target: &Target) -> Result<RegistrationPlan> {
        Ok(self.selection(target)?.review)
    }

    /// Register the reviewed replacement only if it is still the selected physical folder.
    pub fn register_reviewed(&self, target: Target, revision: &str) -> Result<Installation> {
        self.bind(target, Some(revision))
    }

    fn selection(&self, target: &Target) -> Result<Selection> {
        let probe = if target.game.uses_overtone_custody() { Some(target.destination()?.1) } else { None };
        let mut turn = match probe {
            Some(id) => Some(Turn::take(self, &files::fingerprint(&id)?)?),
            None => None,
        };
        let registry = self.lock()?;
        self.idle(target.game)?;
        let opened = target.open(&self.base)?;
        let identity = opened.identity;
        let key = files::fingerprint(&identity)?;
        if probe.is_some_and(|id| id != identity) {
            return Err(Error::Stale);
        }
        if let Some(turn) = &mut turn {
            turn.validate(identity, false)?;
        }
        let digest = turn.as_ref().and_then(Turn::digest);
        let mut prior = Record::load(self, &key)?;
        let mut prior_bindings = Vec::new();
        let mut approvals = Vec::new();
        if let Some(record) = &mut prior {
            if record.quarantine.is_some() {
                return Err(Error::Quarantined);
            }
            if let Some(turn) = &turn {
                record.check_custody(turn)?;
            }
            let epoch = record.others.iter().find(|b| &b.target == target)
                .map_or(&record.epoch, |b| &b.epoch).clone();
            record.select(&epoch)?;
            if &record.target != target || record.view != opened.view {
                return Err(Error::Setup("destination is already bound to another selection"));
            }
        } else if target.game.uses_overtone_custody() {
            let root = files::absolute(&target.root)?;
            self.records(|old_key, old| {
                if old.target.game == target.game && (old.target.root == target.root
                    || old.quarantine.as_ref().is_some_and(|q| q.replacement == identity)
                    || old.target.root.canonicalize().is_ok_and(|at| at == root)) {
                    let retired = old.quarantine.as_ref().ok_or(Error::Replacement)?;
                    approvals.push(retired.revision.clone());
                    prior_bindings.extend(old.bindings(&format!("{old_key}{}", old.epoch)));
                }
                Ok(())
            })?;
            prior_bindings.sort();
            approvals.sort();
        }
        let revision = files::fingerprint(&(target, identity, &opened.view, &prior, &prior_bindings, approvals, digest))?;
        let review = RegistrationPlan { directory_identity: identity, prior_bindings, revision };
        Ok(Selection { turn, _registry: registry, key, opened, prior, review })
    }

    fn bind(&self, target: Target, revision: Option<&str>) -> Result<Installation> {
        let selection = self.selection(&target)?;
        if let Some(approved) = revision {
            if approved != selection.review.revision {
                return Err(Error::Stale);
            }
        } else if !selection.review.prior_bindings.is_empty() {
            return Err(Error::Replacement);
        }
        let epoch = match &selection.prior {
            Some(r) => r.epoch.clone(),
            None => files::token()?,
        };
        let id = format!("{}{epoch}", selection.key);
        let binding = Installation { store: self.clone(), game: target.game, id };
        if selection.prior.is_none() {
            let opened = selection.opened;
            if target.game.uses_overtone_custody() && target.destination()?.1 != opened.identity {
                return Err(Error::Stale);
            }
            if let Some(turn) = &selection.turn {
                turn.recheck()?;
            }
            let record = Record {
                format: 1, epoch, others: Vec::new(), target, identity: opened.identity, view: opened.view,
                current: Receipt::default(), last_revision: None, pending: None,
                custody: None, handoff: None, quarantine: None,
            };
            binding.publish_registration(&record)?;
        }
        Ok(binding)
    }
}

impl Installation {
    fn publish_registration(&self, record: &Record) -> Result<()> {
        if let Err(failure) = self.save(record) {
            self.undo_registration(record).map_err(|_| Error::RegistrationUncertain)?;
            return Err(failure);
        }
        Ok(())
    }

    // Directory sync may fail after publication. Only undo our own unchanged registration.
    fn undo_registration(&self, expected: &Record) -> Result<()> {
        let key = &self.id[..64];
        let Some(actual) = Record::load(&self.store, key)? else { return Ok(()) };
        if files::fingerprint(&actual)? != files::fingerprint(expected)? {
            return Err(Error::RegistrationUncertain);
        }
        std::fs::remove_file(self.store.base.join(format!("{key}.json")))?;
        files::sync_path(&self.store.base)
    }
}

#[cfg(test)]
#[path = "../tests/fixtures/registration.rs"]
mod tests;
