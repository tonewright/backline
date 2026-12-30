// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Select and revalidate the physical directory under the registry lock.

use std::fs::File;

use serde::{Deserialize, Serialize};

use crate::catalog::Opened;
use crate::plan::Receipt;
use crate::store::{Record, split_id};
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

// Keep a fence after unregister so an empty directory never revives a consumed approval.
#[derive(Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Fence {
    cycle: Option<String>,
    pending: Option<String>,
}

impl Fence {
    fn load(store: &Deployment, key: &str) -> Result<Self> {
        let saved: Option<Self> = files::record(&store.base, &format!("{key}.registration"))?;
        let Some(fence) = saved else { return Ok(Self::default()) };
        if fence.cycle.is_none() && fence.pending.is_none()
            || fence.cycle.as_ref().is_some_and(|s| !files::valid_token(s))
            || fence.pending.as_ref().is_some_and(|s| !files::valid_digest(s)) {
            return Err(Error::Record);
        }
        Ok(fence)
    }

    fn save(&self, store: &Deployment, key: &str) -> Result<()> {
        files::save(&store.base, &format!("{key}.registration"), self)
    }

    fn consume(store: &Deployment, key: &str) -> Result<()> {
        Self { cycle: Some(files::token()?), pending: None }.save(store, key)
    }

    fn check(&self, id: &str, revision: &str) -> Result<()> {
        if self.pending.as_ref() != Some(&files::fingerprint(&(id, revision))?) {
            return Err(Error::Stale);
        }
        Ok(())
    }
}

struct Selection {
    fence: Fence,
    _registry: File,
    key: String,
    opened: Opened,
    prior: Option<Record>,
    review: RegistrationPlan,
}

impl Deployment {
    /// Bind one physical destination. Re-registering an identical selection is idempotent.
    pub fn register(&self, target: Target) -> Result<Installation> {
        self.bind(target, None, None)
    }

    /// Preview the new identity and earlier quarantined registrations. Writes no receipt.
    pub fn review_registration(&self, target: &Target) -> Result<RegistrationPlan> {
        Ok(self.selection(target)?.review)
    }

    /// Register the reviewed replacement only if it is still the selected physical folder.
    pub fn register_reviewed(&self, target: Target, revision: &str) -> Result<Installation> {
        self.bind(target, Some(revision), None)
    }

    /// Reserve a fresh ID for a reviewed vacant destination. Save it before register_reserved.
    /// A later reservation supersedes this one. This does not register or lock the destination.
    pub fn reserve_registration(&self, target: &Target, revision: &str) -> Result<String> {
        let mut selected = self.selection(target)?;
        if selected.prior.is_some() || selected.review.revision != revision {
            return Err(Error::Stale);
        }
        let id = format!("{}{}", selected.key, files::token()?);
        selected.fence.pending = Some(files::fingerprint(&(&id, revision))?);
        selected.fence.save(self, &selected.key)?;
        Ok(id)
    }

    /// Create only the reserved binding. After a lost reply look up the saved ID with [Self::target].
    pub fn register_reserved(&self, target: Target, revision: &str, id: &str) -> Result<Installation> {
        self.bind(target, Some(revision), Some(id))
    }

    /// Invalidate a still unused reservation and its review. Never detaches an existing binding.
    pub fn cancel_registration(&self, id: &str, revision: &str) -> Result<()> {
        let (key, _) = split_id(id).ok_or(Error::Stale)?;
        let _registry = self.lock()?;
        Fence::load(self, key)?.check(id, revision)?;
        Fence::consume(self, key)
    }

    /// The binding of the folder `target` names, by its physical identity and whatever its last change left. None where
    /// it has none, or several prefixes share it.
    pub fn bound(&self, target: &Target) -> Result<Option<String>> {
        let _registry = self.lock()?;
        let key = files::fingerprint(&target.open(&self.base)?.identity)?;
        let record = Record::load(self, &key)?.filter(|record| record.others.is_empty());
        Ok(record.map(|record| format!("{key}{}", record.epoch)))
    }

    /// Follow a registered folder that was renamed, or whose library or prefix moved, and answer its binding.
    /// The folder is known by its physical identity, so its receipt and saved originals stay with it, a pending
    /// transaction included. No game file changes. None where this folder has no registration.
    pub fn rebind(&self, target: &Target) -> Result<Option<Installation>> {
        self.check_store(target.game)?;
        let _registry = self.lock()?;
        self.idle(target.game)?;
        let opened = target.open(&self.base)?;
        let key = files::fingerprint(&opened.identity)?;
        let Some(mut record) = Record::load(self, &key)? else { return Ok(None) };
        let _destination = self.lock_file(&crate::access::destination_name(&key), true)?;
        // Several prefixes share a receipt. Which of them moved cannot be told.
        if record.quarantine.is_some() || !record.others.is_empty() || record.target.game != target.game
            || record.target.placement != target.placement {
            return Err(Error::Setup("destination is already bound to another selection"));
        }
        let install = Installation { store: self.clone(), game: target.game, id: format!("{key}{}", record.epoch) };
        if &record.target != target || record.view != opened.view {
            record.target = target.clone();
            record.view = opened.view;
            install.save(&record)?;
        }
        Ok(Some(install))
    }

    fn selection(&self, target: &Target) -> Result<Selection> {
        self.check_store(target.game)?;
        let registry = self.lock()?;
        self.idle(target.game)?;
        let opened = target.open(&self.base)?;
        let identity = opened.identity;
        let key = files::fingerprint(&identity)?;
        let mut prior = Record::load(self, &key)?;
        let mut prior_bindings = Vec::new();
        let mut approvals = Vec::new();
        if let Some(record) = &mut prior {
            if record.quarantine.is_some() {
                return Err(Error::Quarantined);
            }
            let epoch = record.others.iter().find(|b| &b.target == target)
                .map_or(&record.epoch, |b| &b.epoch).clone();
            record.select(&epoch)?;
            if &record.target != target || record.view != opened.view {
                return Err(Error::Setup("destination is already bound to another selection"));
            }
        } else if !target.game.is_example() {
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
        let revision = files::fingerprint(&(target, identity, &opened.view, &prior, &prior_bindings, approvals))?;
        let fence = Fence::load(self, &key)?;
        let revision = match (&prior, &fence.cycle) {
            (None, Some(cycle)) => files::fingerprint(&(&revision, cycle))?,
            _ => revision,
        };
        let review = RegistrationPlan { directory_identity: identity, prior_bindings, revision };
        Ok(Selection { fence, _registry: registry, key, opened, prior, review })
    }

    fn bind(&self, target: Target, revision: Option<&str>, reserved: Option<&str>) -> Result<Installation> {
        let selection = self.selection(&target)?;
        if let Some(approved) = revision {
            if approved != selection.review.revision {
                return Err(Error::Stale);
            }
        } else if !selection.review.prior_bindings.is_empty() {
            return Err(Error::Replacement);
        }
        let epoch = match (&selection.prior, reserved) {
            (None, Some(id)) => {
                let (_, epoch) = split_id(id).filter(|(key, _)| *key == selection.key).ok_or(Error::Stale)?;
                selection.fence.check(id, &selection.review.revision)?;
                epoch.to_owned()
            }
            (_, Some(_)) => return Err(Error::Stale),
            (Some(r), None) => r.epoch.clone(),
            (None, None) => files::token()?,
        };
        let id = format!("{}{epoch}", selection.key);
        let binding = Installation { store: self.clone(), game: target.game, id };
        if selection.prior.is_none() {
            // Burn the ID before publication. A crash here leaves no binding and requires fresh review.
            Fence::consume(self, &selection.key)?;
            self.idle(target.game)?;
            let opened = selection.opened;
            if target.destination()?.1 != opened.identity {
                return Err(Error::Stale);
            }
            let record = Record {
                format: crate::layout::LAYOUTLESS_FORMAT, epoch, others: Vec::new(), target,
                identity: opened.identity, view: opened.view,
                current: Receipt::default(), last_revision: None, pending: None,
                quarantine: None,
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
        let key = self.key();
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
