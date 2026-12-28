// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use crate::{Error, Installation, Plan, Result, RuntimeOrigin, files};

/// Exact game-local selections in an interrupted approval. None on either side means no runtime.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingOrigins {
    /// Committed selection to retain on rollback.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub before: Option<RuntimeOrigin>,
    /// Reviewed selection, never evidence of a committed change.
    #[serde(deserialize_with = "Deserialize::deserialize")]
    pub after: Option<RuntimeOrigin>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Approval {
    target: String,
    revision: String,
    // A missing field identifies an older journal. Explicit null is invalid.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "read_origins")]
    origins: Option<PendingOrigins>,
    // Earlier standalone approvals wrote null. A transfer-bound approval is unsupported.
    #[serde(default, rename = "custody", skip_serializing)]
    _legacy: (),
}

fn read_origins<'de, D: serde::Deserializer<'de>>(input: D) -> std::result::Result<Option<PendingOrigins>, D::Error> {
    PendingOrigins::deserialize(input).map(Some)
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
    /// Absent on older journals and non-game fixtures. Compare both sides with the saved preview.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origins: Option<PendingOrigins>,
}

impl Approval {
    pub(super) fn new(install: &Installation, plan: &Plan) -> Self {
        Self {
            target: install.id().into(),
            revision: plan.revision.clone(),
            origins: plan.local.as_ref().map(|local| PendingOrigins {
                before: local.before.origin(), after: local.after.origin(),
            }),
            _legacy: (),
        }
    }
}

impl super::Journal {
    pub(crate) fn check_origins(&self, record: &crate::store::Record) -> Result<()> {
        let Some(origins) = self.approval.as_ref().and_then(|a| a.origins.as_ref()) else { return Ok(()) };
        if !record.target.game.supports_standalone(record.target.placement)
            || origins.before != record.origin()
            || origins.before.is_none() && origins.after.is_none()
            || matches!(&origins.after, Some(RuntimeOrigin::Development(id)) if !id.valid()) {
            return Err(Error::Record);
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
            && (!files::valid_digest(&saved.revision) || !record.bindings(self.id()).contains(&saved.target)) {
            return Err(Error::Record);
        }
        Ok(Some(PendingDeployment {
            directory_identity: record.identity,
            target: approval.map(|a| a.target.clone()),
            revision: approval.map(|a| a.revision.clone()),
            origins: approval.and_then(|a| a.origins.clone()),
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
            if !files::valid_digest(revision) || approval.revision != revision || approval.target != self.id() {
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
