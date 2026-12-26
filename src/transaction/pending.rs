// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use super::Journal;
use crate::store::Record;
use crate::{Error, Installation, Result, files};

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Approval {
    target: String,
    revision: String,
    custody: Option<String>,
}

/// Read-only identity of an interrupted file transaction. Older journals lack the approval.
#[derive(Debug, Serialize)]
pub struct PendingDeployment {
    /// Physical client directory recorded before the transaction.
    pub directory_identity: [u64; 2],
    /// Original binding, even when inspected through another shared binding.
    pub target: Option<String>,
    /// Backline plan revision supplied at apply.
    pub revision: Option<String>,
}

impl Approval {
    pub(super) fn new(install: &Installation, record: &Record, revision: &str) -> Self {
        Self {
            target: install.id().into(),
            revision: revision.into(),
            custody: record.custody_id().map(String::from),
        }
    }
}

impl Journal {
    pub(crate) fn check_custody(&self, current: Option<&str>) -> Result<()> {
        if let Some(approval) = &self.approval && approval.custody.as_deref() != current {
            return Err(Error::OwnershipUnknown);
        }
        Ok(())
    }
}

impl Installation {
    /// Read the pending approval without exposing mutable journal data.
    pub fn pending_deployment(&self) -> Result<Option<PendingDeployment>> {
        let record = self.record()?;
        let Some(journal) = &record.pending else { return Ok(None) };
        let approval = journal.approval.as_ref();
        if let Some(saved) = approval
            && (!files::valid(&saved.revision, 64) || !record.bindings(self.id()).contains(&saved.target)) {
            return Err(Error::Record);
        }
        Ok(Some(PendingDeployment {
            directory_identity: record.identity,
            target: approval.map(|a| a.target.clone()),
            revision: approval.map(|a| a.revision.clone()),
        }))
    }

    /// Undo only a pending transaction for this binding and reviewed revision.
    pub fn recover_revision(&self, revision: &str) -> Result<()> {
        self.recover_matching(Some(revision))
    }

    /// Roll back an interrupted commit. Repeated recovery after success is a no-op.
    pub fn recover(&self) -> Result<()> {
        self.recover_matching(None)
    }

    fn recover_matching(&self, expected: Option<&str>) -> Result<()> {
        let (_lock, mut record) = self.access(crate::access::Mode::Write)?;
        if let Some(revision) = expected {
            let approval = record.pending.as_ref().and_then(|j| j.approval.as_ref()).ok_or(Error::Stale)?;
            if !files::valid(revision, 64) || approval.revision != revision || approval.target != self.id() {
                return Err(Error::Stale);
            }
        }
        if record.pending.is_none() {
            return Ok(());
        }
        let opened = self.opened(&record, true)?;
        let cache = files::directory(&self.store.objects())?;
        self.undo(&mut record, &opened.dir, &cache)
    }
}
