// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod markers;

use std::collections::BTreeMap;

use cap_fs_ext::DirExt;
use cap_std::fs::Dir;
use serde::{Deserialize, Serialize};

use crate::plan::{Change, Observation, Receipt};
use crate::release::Slot;
use crate::{Action, Error, Game, Intent, Result, Step, files};

/// Existing tool identified and explicitly approved by the owner at its current digest.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    /// Keep ReShade beside its settings using the runtime's loose-file convention.
    Reshade,
    /// Use the independent early name supplied by the WuWa layout.
    Optiscaler,
}

/// Original game slot occupied by a third-party tool.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Proxy {
    /// DXGI proxy.
    Dxgi,
    /// Direct3D 12 proxy.
    D3d12,
}

/// A migration instruction tied to an inspected file, never an arbitrary path.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Addon {
    /// Identity confirmed by the operator.
    pub tool: Tool,
    /// Original slot.
    pub proxy: Proxy,
    /// Previously inspected digest.
    pub sha256: String,
}

impl Addon {
    pub(crate) fn source(&self) -> Slot {
        match self.proxy {
            Proxy::Dxgi => Slot::Dxgi,
            Proxy::D3d12 => Slot::D3d12,
        }
    }

    fn destination(&self) -> Slot {
        match (self.tool, self.proxy) {
            (Tool::Optiscaler, _) => Slot::Winmm,
            (Tool::Reshade, Proxy::Dxgi) => Slot::ReshadeDxgi,
            (Tool::Reshade, Proxy::D3d12) => Slot::ReshadeD3d12,
        }
    }
}

pub(crate) const EXTRA: [Slot; 6] = [
    Slot::ReshadeDxgi, Slot::ReshadeD3d12, Slot::Winmm,
    Slot::DisabledDxgi, Slot::DisabledD3d12, Slot::DisabledWinmm,
];

fn disabled(slot: Slot) -> Slot {
    match slot {
        Slot::ReshadeDxgi => Slot::DisabledDxgi,
        Slot::ReshadeD3d12 => Slot::DisabledD3d12,
        Slot::Winmm => Slot::DisabledWinmm,
        _ => slot,
    }
}

/// A verified relocation, serialized with the same receipt as the original slot.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Relocation {
    /// Original tool and approved fingerprint.
    pub addon: Addon,
    /// Whether this tool is expected at the active name.
    pub enabled: bool,
}

impl Relocation {
    /// Name to verify in the game's binaries directory.
    pub fn name(&self) -> &'static str {
        self.location().name()
    }

    pub(crate) fn location(&self) -> Slot {
        let slot = self.addon.destination();
        if self.enabled { slot } else { disabled(slot) }
    }
}

pub(crate) fn inactive_chain(dir: &Dir) -> Result<bool> {
    let chain = dir.open_dir_nofollow("overtone-chain")?;
    for entry in chain.entries()? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() || !matches!(entry.file_name().to_str(), Some("off" | "kept")) {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(crate) fn inspect(dir: &Dir, seen: &mut Observation, intent: &Intent, receipt: &Receipt) -> Result<()> {
    for slot in EXTRA {
        let managed = receipt.addons.values().any(|a| a.location() == slot);
        let counterpart = receipt.addons.values().any(|a| {
            let at = a.addon.destination();
            [at, disabled(at)].contains(&slot) && a.location() != slot
        });
        let selected = matches!(intent, Intent::Migrate { addons, .. } if addons.iter()
            .any(|a| [a.destination(), disabled(a.destination())].contains(&slot)));
        if counterpart && files::open(dir, slot.name())?.is_some() {
            return Err(Error::Blocked);
        }
        if !managed && !selected && !matches!(intent, Intent::Delegate { .. } | Intent::Reclaim { .. }) {
            continue;
        }
        if let Some(hash) = files::digest(dir, slot.name())? {
            seen.files.insert(slot, hash);
        }
    }
    if let Intent::Migrate { addons, .. } = intent {
        if addons.len() > 2 {
            return Err(Error::Blocked);
        }
        for addon in addons {
            let to = addon.destination();
            let positions = [addon.source(), to, disabled(to)];
            let mut found = positions.into_iter().filter(|s| seen.files.get(s) == Some(&addon.sha256));
            let slot = found.next().ok_or(Error::Stale)?;
            if found.next().is_some() || markers::identify(dir, slot, &addon.sha256)? != Some(addon.tool) {
                return Err(Error::Blocked);
            }
            if addon.tool == Tool::Optiscaler && let Some(hash) = seen.files.get(&Slot::Startup)
                && markers::identify(dir, Slot::Startup, hash)? == Some(Tool::Optiscaler) {
                return Err(Error::Blocked);
            }
        }
    }
    Ok(())
}

pub(crate) fn reconcile(
    game: Game, intent: &Intent, old: &Receipt, seen: &Observation,
    steps: &mut Vec<Step>, changes: &mut Vec<Change>,
) -> Result<BTreeMap<Slot, Relocation>> {
    let mut result = old.addons.clone();
    let mut toggle = false;
    for (&source, item) in &old.addons {
        let at = item.location();
        let hash = &item.addon.sha256;
        if seen.files.get(&at) != Some(hash)
            || old.slots.get(&source).and_then(|o| o.original.as_ref()) != Some(hash) {
            return Err(Error::Blocked);
        }
        if *intent == Intent::Remove {
            if item.enabled {
                changes.push(Change { slot: at, before: Some(hash.clone()), after: None });
                steps.push(Step { name: at.name().into(), action: Action::Remove, reason: Some("restored_to_proxy") });
            } else {
                // A disabled add-on stays disabled even after the deployment is removed.
                if let Some(change) = changes.iter_mut().find(|c| c.slot == source) {
                    change.after = None;
                }
                changes.retain(|c| c.slot != source || c.before.is_some());
                if let Some(step) = steps.iter_mut().find(|s| s.name == source.name() && s.action == Action::Restore) {
                    step.action = Action::Remove;
                    step.reason = Some("kept_disabled");
                }
            }
            result.remove(&source);
        } else if let Intent::SetAddon { proxy, enabled } = intent && *proxy == item.addon.proxy {
            toggle = true;
            if *enabled == item.enabled {
                continue;
            }
            let next = result.get_mut(&source).ok_or(Error::Record)?;
            next.enabled = *enabled;
            let to = next.location();
            if seen.files.contains_key(&to) {
                return Err(Error::Blocked);
            }
            changes.push(Change { slot: to, before: None, after: Some(hash.clone()) });
            changes.push(Change { slot: at, before: Some(hash.clone()), after: None });
            steps.push(relocate(at, to));
        }
    }
    if matches!(intent, Intent::SetAddon { .. }) && !toggle {
        return Err(Error::Setup("no managed add-on in this slot"));
    }
    if let Intent::Migrate { addons, .. } = intent {
        for addon in addons {
            let source = addon.source();
            let to = addon.destination();
            if !game.spec().addons.contains(&to) || old.slots.contains_key(&source) || result.contains_key(&source)
                || result.values().any(|a| a.addon.destination() == to)
                || seen.files.contains_key(&to) && seen.files.contains_key(&disabled(to)) {
                return Err(Error::Blocked);
            }
            if seen.files.contains_key(&to) || seen.files.contains_key(&disabled(to)) {
                let enabled = seen.files.contains_key(&to);
                let item = Relocation { addon: addon.clone(), enabled };
                if seen.files.get(&item.location()) != Some(&addon.sha256)
                    || !steps.iter().any(|s| s.name == source.name() && s.action == Action::Adopt) {
                    return Err(Error::Blocked);
                }
                steps.push(Step { name: item.name().into(), action: Action::Adopt, reason: Some("approved_tool") });
                result.insert(source, item);
                continue;
            }
            if seen.files.get(&source) != Some(&addon.sha256) {
                return Err(Error::Stale);
            }
            result.insert(source, Relocation { addon: addon.clone(), enabled: true });
            changes.insert(0, Change { slot: to, before: None, after: Some(addon.sha256.clone()) });
            steps.insert(0, relocate(source, to));
        }
    }
    Ok(result)
}

fn relocate(from: Slot, to: Slot) -> Step {
    Step { name: format!("{} -> {}", from.name(), to.name()), action: Action::Relocate, reason: None }
}

pub(crate) fn managed(receipt: &Receipt, name: &str) -> bool {
    receipt.addons.values().any(|item| item.location().name() == name)
}

pub(crate) fn selected(intent: &Intent, slot: Slot) -> bool {
    matches!(intent, Intent::Migrate { addons, .. } if addons.iter().any(|a| a.source() == slot))
}

pub(crate) fn compiler_backup(dir: &Dir) -> Result<Option<std::fs::File>> {
    let mut parent = dir.try_clone()?;
    for name in ["overtone-chain", "kept", "game"] {
        match parent.open_dir_nofollow(name) {
            Ok(next) => parent = next,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        }
    }
    files::open(&parent, "dxcompiler.dll")
}
