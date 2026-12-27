// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::catalog::Slot;
use crate::{Game, Release, Result, files};

/// Desired state. Repair never adopts or replaces a different occupant.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum Intent {
    /// Install a complete game-local layout on a clean registration.
    Install {
        /// Runtime version in the accepted index.
        release: String,
        /// Explicit selection retained across upgrades and repair.
        layout: crate::RuntimeLayout,
    },
    /// Install the default or reconcile the selected layout at one exact staged version.
    Ensure {
        /// Runtime version in the accepted index.
        release: String,
    },
    /// Suspend a managed external runtime without releasing its files. Ensure enables it again.
    Disable,
    /// Reconcile the current managed version.
    Repair,
    /// Restore originals and remove unchanged owned files.
    Remove,
}

/// A possible change to a fixed runtime slot.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Change the selected runtime or its enabled state.
    Select,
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
    /// Game-local runtime after a successful commit, if any.
    pub layout: Option<crate::RuntimeLayout>,
    /// Fixed-slot inventories for ready game-local plans with a current or next runtime.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local: Option<crate::LayoutPreview>,
    /// Every local binding affected by this plan, included in the approval.
    pub bindings: Vec<String>,
    /// SHA-256 of the compiler this deployment would restore on removal, when applicable.
    pub original_compiler: Option<String>,
    /// Ordered preview, including conflicts.
    pub steps: Vec<Step>,
    /// Expected identity required for commit.
    pub revision: String,
    /// Original request.
    pub intent: Intent,
    /// Generation inspected.
    pub generation: u64,
    #[serde(skip)]
    pub(crate) bundle: Option<crate::bundle::Selection>,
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

    /// Recheck and commit this reviewed plan on its original installation.
    pub fn apply(&self, install: &crate::Installation) -> Result<crate::Report> {
        install.apply(self.intent.clone(), &self.revision)
    }

    /// Whether committing this ready plan would change files or the ownership record.
    pub fn changed(&self) -> bool {
        self.ready() && self.next.generation != self.generation
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Ownership {
    pub digest: String,
    pub original: Option<String>,
    pub borrowed: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Receipt {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<crate::RuntimeLayout>,
    pub generation: u64,
    // Old standalone receipts serialized an empty owner and relocation map.
    #[serde(default, rename = "external", skip_serializing)]
    pub _legacy: (),
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime: Option<crate::Runtime>,
    pub version: Option<String>,
    pub slots: BTreeMap<Slot, Ownership>,
    #[serde(default, rename = "addons", skip_serializing)]
    pub _addons: EmptyAddons,
}

// Only an empty relocation inventory is compatible with Standalone.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EmptyAddons {}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Change {
    pub slot: Slot,
    pub before: Option<String>,
    pub after: Option<String>,
}

#[derive(Default, Serialize)]
pub(crate) struct Observation {
    pub files: BTreeMap<Slot, String>,
    pub sizes: BTreeMap<Slot, u64>,
    pub conflicts: Vec<&'static str>,
}

impl Observation {
    pub(crate) fn inventory(&self) -> BTreeMap<&'static str, String> {
        self.files.iter().map(|(slot, hash)| (slot.name(), hash.clone())).collect()
    }
}

pub(crate) fn build(
    game: Game, id: &str, intent: Intent, old: &Receipt, release: Option<&Release>, seen: Observation,
) -> Result<Plan> {
    let desired = |slot| release?.artifact(slot).map(|a| &a.sha256);
    let mut next = Receipt {
        // Preserve the receipt format of an existing v1 Standalone installation.
        layout: if old.version.is_some() && old.layout.is_none() { None } else { release.and_then(Release::layout) },
        version: release.map(|r| r.version.clone()),
        generation: old.generation,
        ..Receipt::default()
    };
    // Removal has only the old layout. Inferred legacy defaults are never explicit.
    let explicit = old.layout.or(next.layout);
    let strict = game.strict_layout(explicit);
    let mut changes = Vec::new();
    let mut steps = Vec::new();
    // Retire old activation in reverse dependency order before installing replacements.
    let slots = game.slots();
    let retiring = slots.iter().rev().filter(|&&slot| desired(slot).is_none());
    let installing = slots.iter().filter(|&&slot| desired(slot).is_some());
    for &slot in retiring.chain(installing) {
        let before = seen.files.get(&slot);
        let ours = old.slots.get(&slot);
        let artifact = release.and_then(|r| r.artifact(slot));
        let wanted = artifact.map(|a| &a.sha256);
        if let (Some(artifact), Some(size)) = (artifact, seen.sizes.get(&slot))
            && wanted == before {
            artifact.check_size(*size)?;
        }
        if strict && (ours.is_none() && before.is_some() && matches!(slot, Slot::Dxgi | Slot::Startup)
            || ours.is_some_and(|o| before.is_none() && o.borrowed && intent != Intent::Remove)) {
            steps.push(Step { name: slot.name().into(), action: Action::Block, reason: Some("layout_conflict") });
            continue;
        }
        let Some((action, reason)) = decide(slot, &intent, before, ours, wanted) else {
            continue;
        };
        steps.push(Step { name: slot.name().into(), action, reason });
        if action == Action::Block {
            continue;
        }
        if let Some(digest) = wanted {
            let original = match action {
                Action::Preserve => before.cloned(),
                _ => ours.and_then(|o| o.original.clone()),
            };
            let borrowed = action == Action::Borrow || (action == Action::Keep && ours.is_some_and(|o| o.borrowed));
            next.slots.insert(slot, Ownership { digest: digest.clone(), original, borrowed });
        }
        let after = match action {
            Action::Create | Action::Preserve | Action::Update => wanted.cloned(),
            Action::Remove => None,
            Action::Restore => ours.and_then(|o| o.original.clone()),
            Action::Select | Action::Keep | Action::Borrow | Action::Block => continue,
        };
        changes.push(Change { slot, before: before.cloned(), after });
    }
    for &name in &seen.conflicts {
        steps.push(Step { name: name.into(), action: Action::Block, reason: Some("existing_addon") });
    }
    if next != *old || !changes.is_empty() {
        next.generation = old.generation.checked_add(1).ok_or(crate::Error::Record)?;
    }
    let ready = !steps.iter().any(|s| s.action == Action::Block);
    let local = (ready && (old.selected(game).is_some() || next.selected(game).is_some()))
       .then(|| crate::LayoutPreview::new(game, old, &next, &seen, &changes));
    let revision = if explicit.is_some() {
        files::fingerprint(&(2, id, &intent, old, &next, release, &seen, &steps))?
    } else {
        files::fingerprint(&(1, id, &intent, old, release, &seen, &steps))?
    };
    let original_compiler = next.slots.get(&Slot::Compiler).and_then(|item| item.original.clone());
    Ok(Plan {
        bundle: None, layout: next.selected(game), local,
        bindings: vec![id.into()], original_compiler, steps, revision, intent,
        generation: old.generation, changes, next,
    })
}

fn decide(
    slot: Slot, intent: &Intent, before: Option<&String>, ours: Option<&Ownership>,
    wanted: Option<&String>,
) -> Option<(Action, Option<&'static str>)> {
    use Action::*;
    let module = slot.is_module();
    if module && before.is_some() && (ours.is_some_and(|o| o.borrowed) || (wanted == before && ours.is_none())) {
        // An unowned active module could outlive our compiler or another dependency on removal.
        return Some((Block, Some("external_activation")));
    }
    if intent == &Intent::Remove && ours.is_some_and(|o| o.borrowed) {
        return Some((Keep, Some("borrowed")));
    }
    if let (Some(entry), Some(found)) = (ours, before) && found != &entry.digest {
        return Some((Block, Some("occupant_changed")));
    }
    if wanted.is_some() {
        return Some(match (before, ours) {
            // Recreating a borrowed file would make a later removal delete it.
            (None, Some(entry)) if entry.borrowed => (Block, Some("missing_borrowed")),
            (None, _) => (Create, None),
            (_, None) if before == wanted => (Borrow, None),
            (_, Some(_)) if before == wanted => (Keep, None),
            (_, Some(entry)) if !entry.borrowed => (Update, None),
            (_, None) if slot == Slot::Compiler && matches!(intent, Intent::Ensure { .. } | Intent::Install { .. }) => (Preserve, None),
            _ => (Block, Some("foreign_occupant")),
        });
    }
    if let Some(entry) = ours {
        return Some(match (entry.borrowed, &entry.original, before) {
            (true, _, _) => (Keep, None),
            (_, Some(_), _) => (Restore, None),
            (_, None, Some(_)) => (Remove, None),
            _ => (Keep, None),
        });
    }
    if slot == Slot::Dxgi && before.is_some() && intent != &Intent::Remove {
        return Some((Block, Some("incompatible_dxgi")));
    }
    None
}

#[cfg(test)]
mod tests;
