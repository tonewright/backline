// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use crate::{Error, GraphicsSelection, Installation, Intent, Result, RuntimeLayout, access::Mode,
            catalog::Opened, files, profile, route, store::Record};

/// Reviewable external start for a game-local deployment. Bind the entire value to the host's approval.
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

/// One reviewed, unchanged Standalone deployment.
/// Bind this entire value and the host's route evidence to separate one-use Play consent.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExternalPlayReview {
    /// Installed, signed release.
    pub release: String,
    /// Receipt generation reviewed.
    pub generation: u64,
    /// Graphics request, profile and tier evidence for this binding.
    pub preflight: ExternalPreflight,
    /// Revision of the ready, unchanged [Intent::Repair] plan. No repair is performed.
    pub deployment_revision: String,
    /// Identity of this review, including the last committed deployment.
    pub revision: String,
}

/// Manual Play approval for one verified development build. Recheck producer trust before use.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DevelopmentPlayReview {
    /// Exact authenticated runtime identity.
    pub build: crate::DevelopmentId,
    /// Receipt generation reviewed.
    pub generation: u64,
    /// Graphics request, profile and tier evidence.
    pub preflight: ExternalPreflight,
    /// Unchanged Repair approval.
    pub deployment_revision: String,
    /// One review bound to this installation, deployment and route.
    pub revision: String,
}

enum Reviewed {
    Signed(ExternalPlayReview),
    Development(DevelopmentPlayReview),
}

#[derive(Clone, Copy)]
pub(crate) enum ExternalPlay<'a> {
    Reserve(&'a ExternalPlayReview),
    Development(&'a DevelopmentPlayReview),
    Dispatch(&'a [String]),
}

impl Installation {
    /// Review the graphics and tier options for an external start under the registered game's policy.
    /// Currently available for a single Windows WuWa GameLocal binding.
    /// Pass only current graphics and tier options. Unknown or repeated options are refused.
    /// Use [Self::preflight] for direct starts.
    pub fn preflight_external(&self, options: &[String]) -> Result<ExternalPreflight> {
        let (_locks, record) = self.access(Mode::Review)?;
        record.require_settled()?;
        self.opened(&record, false)?;
        self.external_review(&record, options)
    }

    fn external_review(&self, record: &Record, options: &[String]) -> Result<ExternalPreflight> {
        let route::ExternalOptions { graphics, options, content } = route::external(record, options)?;
        let settings = profile::revision(record)?;
        let revision = files::fingerprint(&("external-preflight-v2", self.id(), record.identity, &record.target,
            &record.view, graphics, &options, settings, content))?;
        Ok(ExternalPreflight { graphics, options, revision })
    }

    /// Review routine external Play on a current, explicit Standalone binding.
    /// Implicit graphics require informed consent and leave the renderer unconfirmed.
    pub fn review_external_play(&self, options: &[String]) -> Result<ExternalPlayReview> {
        match self.review_play(options)? {
            Reviewed::Signed(review) => Ok(review),
            Reviewed::Development(_) => Err(Error::Blocked),
        }
    }

    /// Check the same manual route for the exact development build authorized on this handle.
    pub fn review_development_play(&self, options: &[String]) -> Result<DevelopmentPlayReview> {
        match self.review_play(options)? {
            Reviewed::Development(review) => Ok(review),
            Reviewed::Signed(_) => Err(Error::Blocked),
        }
    }

    fn review_play(&self, options: &[String]) -> Result<Reviewed> {
        let (_locks, record) = self.access(Mode::Review)?;
        record.require_settled()?;
        let opened = self.opened(&record, false)?;
        let review = self.play_review(&record, &opened, options)?;
        self.store.idle(record.target.game)?;
        Ok(review)
    }

    fn play_review(&self, record: &Record, opened: &Opened, options: &[String]) -> Result<Reviewed> {
        let receipt = &record.current;
        if !record.target.supports_external_play()
            || receipt.layout != Some(RuntimeLayout::Standalone) {
            return Err(Error::Blocked);
        }
        let last = record.last_revision.as_deref().filter(|id| files::valid_digest(id)).ok_or(Error::Record)?;
        let preflight = self.external_review(record, options)?;
        // Require current eligibility even when no file needs changing.
        let plan = self.inspect_opened(record, Intent::Repair, opened, false)?;
        if !plan.ready() || plan.changed() || plan.local.is_none() {
            return Err(Error::Blocked);
        }
        if let Some(original) = &plan.original_compiler {
            crate::cache::verify(&files::directory(&self.store.objects())?, original, None)?;
        }
        let revision = files::fingerprint(&("external-current-v1", &preflight, &plan.revision, last))?;
        match (&receipt.version, &receipt.development) {
            (Some(release), None) => Ok(Reviewed::Signed(ExternalPlayReview {
                release: release.clone(), generation: receipt.generation, preflight,
                deployment_revision: plan.revision, revision,
            })),
            (None, Some(build)) => Ok(Reviewed::Development(DevelopmentPlayReview {
                build: build.clone(), generation: receipt.generation, preflight,
                deployment_revision: plan.revision, revision,
            })),
            _ => Err(Error::Record),
        }
    }

    pub(crate) fn external_authorization(
        &self, record: &Record, opened: &Opened, play: ExternalPlay<'_>,
    ) -> Result<String> {
        use ExternalPlay::*;
        let options = match play {
            Reserve(review) => &review.preflight.options,
            Development(review) => &review.preflight.options,
            Dispatch(options) => options,
        };
        match (play, self.play_review(record, opened, options)?) {
            (Reserve(saved), Reviewed::Signed(now)) if *saved == now => Ok(now.revision),
            (Development(saved), Reviewed::Development(now)) if *saved == now => Ok(now.revision),
            (Dispatch(_), Reviewed::Signed(now)) => Ok(now.revision),
            (Dispatch(_), Reviewed::Development(now)) => Ok(now.revision),
            _ => Err(Error::Stale),
        }
    }
}
