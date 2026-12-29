// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Backline manages Overtone installations.
//!
//! Open a [Deployment], register a [Target], then preview changes with [Installation::plan].
//! Only a matching revision can commit. See `examples/launcher.rs`.

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

#[cfg(doctest)]
#[doc = include_str!("../docs/INTEGRATION.md")]
struct Integration;

#[cfg(doctest)]
#[doc = include_str!("../docs/ONE-WAY-IN.md")]
struct Standalone;

#[cfg(doctest)]
#[doc = include_str!("../docs/ACTIVATION.md")]
struct ExternalActivation;

mod access;
mod acquisition;
mod activation;
mod bundle;
mod cache;
mod catalog;
mod chain;
mod development;
mod discovery;
mod files;
mod graphics;
mod handoff;
mod layout;
mod plan;
mod presentation;
mod profile;
mod registration;
mod release;
mod retirement;
mod route;
mod store;
mod transaction;
mod external;

pub use acquisition::{AcceptedCatalog, Source};
pub use layout::{DeploymentPreview, FileInventory};
pub use activation::Activation;
pub use bundle::{Collection, Runtime};
pub use graphics::{Conflict, GraphicsApi, GraphicsTool, LaunchProfile, Resource};
pub use access::{ReadGuard, Registration};
pub use development::{DevelopmentAuthority, DevelopmentBuild, DevelopmentEnrollment, DevelopmentId,
                      DevelopmentRole, DevelopmentTrust, RuntimeOrigin};
/// Inert producer exchange vectors. Contains public test keys only. Grants no runtime authority.
#[cfg(feature = "development-fixtures")]
pub const DEVELOPMENT_VECTORS: &str = include_str!("../tests/fixtures/development-v1.json");
pub use discovery::{DiscoveryGuard, LookupGuard};
pub use cache::Eviction;
pub use catalog::{DiscoveryHints, Environment, Game, Placement, Requirements, RuntimeLayout, Target, View};
pub use handoff::{Activity, Dispatch, Reservation};
pub use plan::{Action, Intent, Plan, Step};
pub use presentation::PresentationIdentity;
/// The same Prelude types used by the catalog and observation APIs.
pub use prelude_launch as prelude;
pub use prelude_launch::Snapshot;
pub use profile::{Edit, SETTINGS_VERSION, SettingsPlan};
pub use registration::RegistrationPlan;
pub use retirement::{DirectoryState, Retirement};
pub use release::{Artifact, Release};
pub use store::{Deployment, Installation, Status};
pub use transaction::{DeploymentReview, Inspection, Occupant, PendingDeployment, PendingOrigins, Report};
pub use route::GraphicsSelection;
pub use external::{DevelopmentPlayReview, ExternalPlayReview, ExternalPreflight};

/// A failed check prevents authorization. Inspect state after interrupted writes.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// Storage failed during registration. Inspect the physical key before retrying.
    #[error("registration could not be confirmed, check the physical binding")]
    RegistrationUncertain,
    /// The physical folder was replaced. Review the obsolete registration separately.
    #[error("review retirement of the previous registration before registering this replacement")]
    Replacement,
    /// An obsolete registration still protects this identity and its backups.
    #[error("this directory identity is quarantined")]
    Quarantined,
    /// This game requires one shared Backline store across product processes.
    #[error("use Deployment::open_user() for this installation")]
    SharedStoreRequired,
    /// The caller stopped at a verified file boundary.
    #[error("operation cancelled")]
    Cancelled,
    /// A concurrent operation holds the store.
    #[error("another operation is in progress")]
    Busy,
    /// The game is active or cannot be safely observed.
    #[error("target is held ({0:?})")]
    Held(Activity),
    /// A pin, signature, expiration or compatibility check failed.
    #[error("release rejected: {0}")]
    Release(&'static str),
    /// The caller needs to change a selection.
    #[error("setup required: {0}")]
    Setup(&'static str),
    /// The host does not support this layout.
    #[error("prefix-only activation has not been verified for this release")]
    LayoutUnverified,
    /// A file failed a containment or ownership check.
    #[error("unsafe or ambiguous path: {0}")]
    UnsafePath(String),
    /// A preview has blockers.
    #[error("resolve deployment conflicts first")]
    Blocked,
    /// A displaced original cannot be safely reinstated. Keep the receipt and recover the backup.
    #[error("the saved original is missing or damaged")]
    MissingOriginal,
    /// An earlier transaction did not finish.
    #[error("explicit recovery is required")]
    RecoveryRequired,
    /// A target, release, approval or reservation changed.
    #[error("the selection changed, refresh the preview")]
    Stale,
    /// A persistent record has an unknown format or is corrupt.
    #[error("unrecognized or damaged deployment record")]
    Record,
    /// The operating system rejected an operation.
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

impl Error {
    /// Stable machine-readable category. Human text can change.
    pub fn code(&self) -> &'static str {
        match self {
            Self::RegistrationUncertain => "registration_uncertain",
            Self::Replacement => "replacement_review_required",
            Self::Quarantined => "quarantined",
            Self::SharedStoreRequired => "shared_store_required",
            Self::Cancelled => "cancelled",
            Self::Busy => "busy",
            Self::Held(Activity::Unknown) => "activity_unknown",
            Self::Held(_) => "active",
            Self::Release(_) => "release_rejected",
            Self::Setup(_) => "setup_required",
            Self::LayoutUnverified => "layout_unverified",
            Self::UnsafePath(_) => "unsafe_path",
            Self::MissingOriginal => "missing_original",
            Self::Blocked => "conflict",
            Self::RecoveryRequired => "recovery_required",
            Self::Stale => "stale_plan",
            Self::Record => "record_invalid",
            Self::Io(e) if e.kind() == std::io::ErrorKind::PermissionDenied => "permission_refused",
            Self::Io(_) => "io",
        }
    }
}

/// Progress before starting a file. Return false to cancel. Never reenter Backline from the callback.
#[derive(Clone, Copy, Debug)]
pub struct Progress<'a> {
    /// Fixed destination or source basename.
    pub name: &'a str,
    /// Number of completed or already present files.
    pub completed: usize,
    /// Number of files in the operation.
    pub total: usize,
}

/// Outcomes of Backline operations.
pub type Result<T> = std::result::Result<T, Error>;

// Serde otherwise skips extra fields on internally tagged unit variants,
// even with deny_unknown_fields on the enum.
fn no_fields<'de, D: serde::Deserializer<'de>>(input: D) -> std::result::Result<(), D::Error> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Empty {}

    <Empty as serde::Deserialize>::deserialize(input).map(|_| ())
}

// A Linux test child can briefly retain another thread's file locks between fork and exec.
#[cfg(all(test, target_os = "linux"))]
static FIXTURE_FORK: std::sync::RwLock<()> = std::sync::RwLock::new(());

#[cfg(test)]
#[path = "../tests/fixtures/one_way.rs"]
mod one_way;
