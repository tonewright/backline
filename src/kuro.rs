// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use crate::{Environment, Error, Game, Installation, Intent, Placement, Result, access::Mode,
            catalog::Opened, files, profile, route::{self, Route}, store::Record};

/// What the external route requests. Neither case establishes the active renderer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KuroGraphics {
    /// Exactly one recognized DirectX 12 request.
    ExplicitDx12,
    /// No graphics option. Requires separate consent to trial an unknown backend.
    ImplicitUnconfirmed,
}

/// Reviewable Windows WuWa route. Bind the entire value to the host's approval.
/// This survives a layout migration and grants no deployment or launch authority.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KuroPreflight {
    /// Requested graphics selection, never a renderer observation.
    pub graphics: KuroGraphics,
    /// Normalized graphics and tier options only. Preserve the explicit spelling.
    pub options: Vec<String>,
    /// Fingerprint of the binding, runtime profile, options and selected content evidence.
    pub revision: String,
}

#[derive(Clone, Copy)]
pub(crate) enum Trial<'a> {
    Reserve(&'a KuroPreflight, &'a str),
    Dispatch(&'a [String]),
}

impl Installation {
    /// Review only the known graphics and tier options for manual Play through Kuro.
    /// Reject unknown options. Never pass a previous client's command as current evidence.
    pub fn preflight_kuro(&self, options: &[String]) -> Result<KuroPreflight> {
        let (_locks, record) = self.access(Mode::Review)?;
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        self.opened(&record, false)?;
        let review = self.kuro_review(&record, options)?;
        record.recheck_custody()?;
        Ok(review)
    }

    fn kuro_review(&self, record: &Record, options: &[String]) -> Result<KuroPreflight> {
        if record.target.game != Game::Wuwa || record.target.placement != Placement::GameLocal
            || record.target.environment != Environment::Windows || !record.others.is_empty() {
            return Err(Error::Blocked);
        }
        let requirements = Game::Wuwa.requirements();
        requirements.validate_route(options, Route::Kuro)?;
        let present = |option: &str| options.iter().any(|arg| arg.eq_ignore_ascii_case(option));
        let graphics = if requirements.graphics.iter().any(|option| present(option)) {
            KuroGraphics::ExplicitDx12
        } else {
            KuroGraphics::ImplicitUnconfirmed
        };
        let options: Vec<_> = requirements.graphics.iter().chain(requirements.tiers)
            .filter(|option| present(option)).map(|s| s.to_string()).collect();
        let settings = profile::revision(record)?;
        let content = route::content(record, &options, Route::Kuro)?;
        let revision = files::fingerprint(&("kuro-v1", self.id(), record.identity, &record.target,
            &record.view, graphics, &options, settings, content))?;
        Ok(KuroPreflight { graphics, options, revision })
    }

    pub(crate) fn kuro_authorization(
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
        let current = self.kuro_review(record, options)?;
        if let Trial::Reserve(review, rollback) = trial
            && (undo.revision != rollback || current != *review) {
            return Err(Error::Stale);
        }
        files::fingerprint(&("kuro-dispatch-v1", current, undo.revision, &record.last_revision))
    }
}
