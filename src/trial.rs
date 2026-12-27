// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use crate::{Error, GraphicsSelection, Installation, Intent, Result, access::Mode,
            catalog::Opened, files, profile, route, store::Record};

/// Reviewable external start for a game-local deployment. Bind the entire value to the host's approval.
/// This survives a layout migration and grants no deployment or launch authority.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalPreflight {
    /// Requested graphics selection, never a renderer observation.
    pub graphics: GraphicsSelection,
    /// Normalized graphics and tier options only. Preserve the explicit spelling.
    pub options: Vec<String>,
    /// Fingerprint of the binding, runtime profile, options and selected content evidence.
    pub revision: String,
}

#[derive(Clone, Copy)]
pub(crate) enum Trial<'a> {
    Reserve(&'a ExternalPreflight, &'a str),
    Dispatch(&'a [String]),
}

impl Installation {
    /// Review the graphics and tier options for an external start under the registered game's policy.
    /// Currently available for a single Windows WuWa GameLocal binding before or after migration.
    /// Pass only current graphics and tier options. Unknown or repeated options are refused.
    /// Use [Self::preflight] for direct starts and [Self::prepare_external_trial] to reserve.
    pub fn preflight_external(&self, options: &[String]) -> Result<ExternalPreflight> {
        let (_locks, record) = self.access(Mode::Review)?;
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        self.opened(&record, false)?;
        let review = self.external_review(&record, options)?;
        record.recheck_custody()?;
        Ok(review)
    }

    fn external_review(&self, record: &Record, options: &[String]) -> Result<ExternalPreflight> {
        let route::ExternalOptions { graphics, options, content } = route::external(record, options)?;
        let settings = profile::revision(record)?;
        let revision = files::fingerprint(&("external-trial-v1", self.id(), record.identity, &record.target,
            &record.view, graphics, &options, settings, content))?;
        Ok(ExternalPreflight { graphics, options, revision })
    }

    pub(crate) fn trial_authorization(
        &self, record: &Record, opened: &Opened, trial: Trial<'_>,
    ) -> Result<String> {
        // A ready layout rollback verifies both signed layouts, current files and saved originals.
        let undo = self.inspect_opened(record, Intent::RollbackLayout, opened, false)?;
        if !undo.ready() {
            return Err(Error::Blocked);
        }
        let options = match trial {
            Trial::Reserve(review, _) => review.options.as_slice(),
            Trial::Dispatch(options) => options,
        };
        let current = self.external_review(record, options)?;
        if let Trial::Reserve(review, rollback) = trial
            && (undo.revision != rollback || current != *review) {
            return Err(Error::Stale);
        }
        files::fingerprint(&("external-trial-dispatch-v1", current, undo.revision, &record.last_revision))
    }
}
