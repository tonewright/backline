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
struct LocalLayouts;

mod access;
mod acquisition;
mod activation;
mod addons;
mod bundle;
mod cache;
mod catalog;
mod chain;
mod custody;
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
mod trial;

pub use acquisition::{AcceptedCatalog, Source};
pub use layout::{LayoutImage, LayoutPreview};
pub use activation::Activation;
pub use bundle::{Collection, Runtime};
pub use graphics::{Conflict, GraphicsApi, GraphicsTool, LaunchProfile, Resource};
pub use addons::{Addon, Proxy, Relocation, Tool};
pub use access::{ReadGuard, Registration};
pub use discovery::{DiscoveryGuard, LookupGuard};
pub use cache::Eviction;
pub use catalog::{DiscoveryHints, Environment, Game, Placement, Requirements, RuntimeLayout, Target, View};
pub use handoff::{Activity, Dispatch, Reservation};
pub use plan::{Action, Intent, Plan, Step};
pub use presentation::PresentationIdentity;
/// The same Prelude types used by the catalog and observation APIs.
pub use prelude_launch as prelude;
pub use prelude_launch::Snapshot;
pub use profile::{Edit, SettingsPlan};
pub use registration::RegistrationPlan;
pub use retirement::{DirectoryState, Retirement};
pub use release::{Artifact, Release};
pub use store::{Deployment, Installation, Status};
pub use transaction::{Inspection, Occupant, PendingDeployment, Report};
pub use route::GraphicsSelection;
pub use trial::{ExternalCurrentReview, ExternalPreflight};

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
    /// WuWa writers must be visible to Overtone through the shared user store.
    #[error("use Deployment::open_user() to coordinate WuWa ownership")]
    SharedStoreRequired,
    /// The previous owner must first complete a reviewed release.
    #[error("request an Overtone release for this installation")]
    HandoffRequired,
    /// Overtone needs to recover an interrupted release or return.
    #[error("finish or recover Overtone's handoff first")]
    HandoffUnfinished,
    /// The custody record could not safely identify an eligible handoff.
    #[error("verify the Overtone custody record and shared user store")]
    OwnershipUnknown,
    /// The registered folder belongs to a different owner.
    #[error("the installation belongs to another owner")]
    OwnedElsewhere,
    /// The released inventory no longer matches disk.
    #[error("the released files differ from Overtone's inventory")]
    InventoryChanged,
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
            Self::HandoffRequired => "handoff_required",
            Self::HandoffUnfinished => "handoff_unfinished",
            Self::OwnershipUnknown => "ownership_unknown",
            Self::OwnedElsewhere => "owned_elsewhere",
            Self::InventoryChanged => "files_changed",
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

// A Linux test child can briefly retain another thread's file locks between fork and exec.
#[cfg(all(test, target_os = "linux"))]
static FIXTURE_FORK: std::sync::RwLock<()> = std::sync::RwLock::new(());

#[cfg(test)]
#[path = "../tests/fixtures/one_way.rs"]
mod one_way;
