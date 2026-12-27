// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

use serde::Serialize;

use crate::store::Record;
use crate::{Error, Game, Installation, Intent, LaunchProfile, Placement, Release, Requirements, Result, files};

/// Versioned input for a compatible launch owner. No permission to start until dispatch succeeds.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Activation {
    /// Contract version. Refuse an unsupported value before dispatch.
    pub v: u32,
    /// Registered target for this reservation.
    pub target: String,
    /// Runtime layout.
    pub placement: Placement,
    /// Game whose route and requirements were checked.
    pub game: Game,
    /// Runtime-visible executable from the selected binding.
    pub client: String,
    /// Immutable host directory, valid for the duration of this hold.
    pub directory: PathBuf,
    /// Directory as seen by this Windows process or Wine prefix.
    pub guest_directory: String,
    /// Host manifest containing the same release metadata.
    pub manifest: PathBuf,
    /// SHA-256 of the exact manifest bytes.
    pub manifest_sha256: String,
    /// Verified version, destinations, and artifact digests.
    pub release: Release,
    /// Requirements the launcher must honor when dispatching.
    pub requirements: Requirements,
}

impl Installation {
    // Keep the original reservation revision stable for adapters without presentation binding.
    pub(crate) fn activation_revision(
        &self, record: &Record, opened: &crate::catalog::Opened, profile: Option<&LaunchProfile>,
    ) -> Result<(String, Option<Activation>)> {
        crate::profile::check(record)?;
        if let Some(profile) = profile {
            if !profile.conflicts(record.target.game)?.is_empty() {
                return Err(Error::Blocked);
            }
            crate::route::check_arguments(record, &profile.arguments)?;
        }
        let plan = self.inspect_opened(record, Intent::Repair, opened, true)?;
        if !plan.ready() || plan.changed() {
            return Err(Error::Stale);
        }
        if record.target.placement == Placement::GameLocal {
            if plan.bundle.is_some() {
                return Err(Error::Blocked);
            }
            return Ok((plan.revision, None));
        }
        let profile = profile.ok_or(Error::Blocked)?;
        let runtime = record.current.runtime.as_ref().filter(|r| r.enabled).ok_or(Error::Blocked)?;
        let bundle = plan.bundle.ok_or(Error::Blocked)?;
        let directory = self.store.base.join(format!("runtime-{}", runtime.id));
        let activation = Activation {
            v: 1, target: self.id.clone(), placement: record.target.placement,
            game: record.target.game, client: record.view.client.clone(),
            guest_directory: record.target.environment.runtime_path(&directory)?,
            manifest: directory.join(crate::bundle::MANIFEST), directory,
            manifest_sha256: bundle.manifest_hash().into(),
            release: bundle.release, requirements: record.target.game.requirements(),
        };
        Ok((files::fingerprint(&(&plan.revision, profile, &activation))?, Some(activation)))
    }
}
