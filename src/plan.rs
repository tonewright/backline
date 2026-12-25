// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::release::Slot;
use crate::{Game, Release, Result, files};

/// Desired state. Repair never adopts or replaces a different occupant.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Intent {
    /// Install or reconcile one exact staged version.
    Ensure {
        /// Runtime version in the accepted index.
        release: String,
    },
    /// Reconcile the current managed version.
    Repair,
    /// Restore originals and remove unchanged owned files.
    Remove,
}

/// A possible change to a fixed runtime slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// No file mutation.
    Keep,
    /// A matching file already existed. Never delete it.
    Borrow,
    /// A new managed file.
    Create,
    /// Save a game compiler before deployment.
    Preserve,
    /// Replace a proven managed file.
    Update,
    /// Remove an obsolete managed file.
    Remove,
    /// Reinstate the displaced original.
    Restore,
    /// Preserve a file and require the caller to resolve a conflict.
    Block,
}

/// One preview row. A blocking row prevents the entire commit.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct Step {
    /// Stable basename or conflict category.
    pub name: String,
    /// Predicted operation.
    pub action: Action,
    /// Stable reason for a warning or refusal.
    pub reason: Option<&'static str>,
}

/// Read-only description of desired state. The executor always recomputes it.
#[derive(Clone, Debug, Serialize)]
pub struct Plan {
    /// Ordered preview, including conflicts.
    pub steps: Vec<Step>,
    /// Expected identity required for commit.
    pub revision: String,
    /// Original request.
    pub intent: Intent,
    /// Generation inspected.
    pub generation: u64,
    #[serde(skip)]
    pub(crate) changes: Vec<Change>,
    #[serde(skip)]
    pub(crate) next: Receipt,
}

impl Plan {
    /// True if no slot blocks the entire operation.
    pub fn ready(&self) -> bool {
        !self.steps.iter().any(|s| s.action == Action::Block)
    }

    /// Whether this plan would change files or the ownership record.
    pub fn changed(&self) -> bool {
        self.next.generation != self.generation
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Ownership {
    pub digest: String,
    pub original: Option<String>,
    pub borrowed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Receipt {
    pub generation: u64,
    pub version: Option<String>,
    pub slots: BTreeMap<Slot, Ownership>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Change {
    pub slot: Slot,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Default, Serialize)]
pub(crate) struct Observation {
    pub files: BTreeMap<Slot, String>,
    pub conflicts: Vec<&'static str>,
}

pub(crate) fn build(
    game: Game, id: &str, intent: Intent, old: &Receipt, release: Option<&Release>, seen: Observation,
) -> Result<Plan> {
    let desired = |slot| release?.artifacts.iter().find(|a| a.slot == slot).map(|a| &a.sha256);
    let mut next = Receipt {
        version: release.map(|r| r.version.clone()),
        generation: old.generation,
        ..Receipt::default()
    };
    let mut changes = Vec::new();
    let mut steps = Vec::new();
    let mut slots = Slot::all(game).to_vec();
    // Retire old activation in reverse dependency order before installing replacements.
    slots.sort_by_key(|s| (desired(*s).is_some(), if desired(*s).is_some() { *s as i32 } else { -(*s as i32) }));
    for slot in slots {
        let before = seen.files.get(&slot);
        let ours = old.slots.get(&slot);
        let wanted = desired(slot);
        let mut reason = None;
        let mut after = before.cloned();
        let action = if let Some(entry) = ours
            && before.is_some_and(|b| b != &entry.digest) {
            reason = Some("occupant_changed");
            Action::Block
        } else if let Some(digest) = wanted {
            let mut ownership = ours.cloned().unwrap_or_else(|| Ownership {
                digest: digest.clone(), original: None, borrowed: false,
            });
            ownership.digest = digest.clone();
            let action = if before == Some(digest) {
                if ours.is_none() {
                    ownership.borrowed = true;
                    Action::Borrow
                } else {
                    Action::Keep
                }
            } else if before.is_none() {
                ownership.borrowed = false;
                after = Some(digest.clone());
                Action::Create
            } else if ours.is_some_and(|o| !o.borrowed) {
                after = Some(digest.clone());
                Action::Update
            } else if slot == Slot::Compiler && ours.is_none() && matches!(intent, Intent::Ensure { .. }) {
                ownership.original = before.cloned();
                after = Some(digest.clone());
                Action::Preserve
            } else if slot == Slot::Startup && ours.is_none() {
                steps.push(Step { name: slot.name().into(), action: Action::Keep, reason: Some("optional_slot_occupied") });
                continue;
            } else {
                reason = Some("foreign_occupant");
                Action::Block
            };
            next.slots.insert(slot, ownership);
            action
        } else if let Some(entry) = ours {
            if entry.borrowed {
                Action::Keep
            } else {
                after.clone_from(&entry.original);
                match (&after, before) {
                    (Some(_), _) => Action::Restore,
                    (None, Some(_)) => Action::Remove,
                    _ => Action::Keep,
                }
            }
        } else if slot == Slot::Dxgi && game == Game::Zzz && before.is_some() && release.is_some() {
            reason = Some("incompatible_dxgi");
            Action::Block
        } else {
            continue;
        };
        steps.push(Step { name: slot.name().into(), action, reason });
        if before != after.as_ref() {
            changes.push(Change { slot, before: before.cloned(), after });
        }
    }
    for &name in &seen.conflicts {
        steps.push(Step { name: name.into(), action: Action::Block, reason: Some("existing_addon") });
    }
    if next != *old || !changes.is_empty() {
        next.generation = old.generation.checked_add(1).ok_or(crate::Error::Record)?;
    }
    let revision = files::fingerprint(&(1, id, &intent, old, release, &seen, &steps))?;
    Ok(Plan { steps, revision, intent, generation: old.generation, changes, next })
}

#[cfg(test)]
mod tests;
