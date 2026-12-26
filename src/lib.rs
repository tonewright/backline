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
mod discovery;
mod files;
mod graphics;
mod handoff;
mod layout;
mod plan;
mod presentation;
mod profile;
mod release;
mod route;
mod store;
mod transaction;

pub use acquisition::Source;
pub use layout::{LayoutImage, LayoutPreview, RuntimeLayout};
pub use activation::Activation;
pub use bundle::{Collection, Runtime};
pub use graphics::{Conflict, GraphicsApi, GraphicsTool, LaunchProfile, Resource};
pub use addons::{Addon, Proxy, Relocation, Tool};
pub use access::{ReadGuard, Registration};
pub use discovery::{DiscoveryGuard, LookupGuard};
pub use cache::Eviction;
pub use catalog::{Environment, Game, Placement, Requirements, Target, View};
pub use handoff::{Activity, Dispatch, Reservation};
pub use plan::{Action, Intent, Plan, Step};
pub use presentation::PresentationIdentity;
/// The same Prelude types used by the catalog and observation APIs.
pub use prelude_launch as prelude;
pub use prelude_launch::Snapshot;
pub use profile::{Edit, SettingsPlan};
pub use release::{Artifact, Release};
pub use store::{Deployment, Installation, Status};
pub use transaction::{Inspection, Occupant, Report};

/// A failed check prevents authorization. Inspect state after interrupted writes.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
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

#[cfg(test)]
#[path = "../tests/fixtures/one_way.rs"]
mod one_way;
