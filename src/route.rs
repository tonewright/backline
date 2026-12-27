// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

mod wuwa;

use std::ffi::OsString;

use serde::{Deserialize, Serialize};

use crate::catalog::{ExternalPolicy, TexturePolicy};
use crate::{Error, Installation, Placement, Requirements, Result, store::Record};

/// What the external route requests. Neither case establishes the active renderer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GraphicsSelection {
    /// Exactly one recognized DirectX 12 request.
    ExplicitDx12,
    /// No graphics option. The user must approve a trial with an unknown backend.
    ImplicitUnconfirmed,
}

#[derive(Clone, Copy, PartialEq)]
enum Policy {
    Strict,
    External,
}

struct Selection {
    graphics: Option<&'static str>,
    tier: Option<&'static str>,
}

impl Requirements {
    /// Validate already tokenized, effective game arguments. No shell parsing or argument rewriting.
    pub fn validate(&self, arguments: &[String]) -> Result<()> {
        self.select(arguments, Policy::Strict).map(|_| ())
    }

    fn select(&self, arguments: &[String], policy: Policy) -> Result<Selection> {
        let mut selected = Selection { graphics: None, tier: None };
        let ambiguous = || Error::Setup("check the graphics and texture tier options");
        for arg in arguments {
            let find = |options: &'static [&'static str]| {
                options.iter().copied().find(|option| option.eq_ignore_ascii_case(arg))
            };
            if find(self.incompatible).is_some() {
                return Err(Error::Setup("incompatible graphics option"));
            }
            if let Some(flag) = find(self.graphics) {
                if selected.graphics.replace(flag).is_some() {
                    return Err(ambiguous());
                }
            } else if let Some(tier) = find(self.tiers) {
                if selected.tier.replace(tier).is_some() {
                    return Err(ambiguous());
                }
            } else if TexturePolicy::reserved(arg) {
                return Err(Error::Setup("unknown texture tier"));
            } else if policy == Policy::External {
                return Err(Error::Setup("unknown external graphics or texture option"));
            }
        }
        if (policy == Policy::Strict && !self.graphics.is_empty() && selected.graphics.is_none())
            || (!self.tiers.is_empty() && selected.tier.is_none()) {
            return Err(ambiguous());
        }
        Ok(selected)
    }
}

impl Installation {
    /// Check the caller's effective arguments, installed tier and runtime paths while idle.
    /// This does not reserve a start or prove that a launcher honors these arguments.
    pub fn preflight(&self, arguments: &[String]) -> Result<()> {
        let (_locks, record) = self.access(crate::access::Mode::Review)?;
        record.require_settled()?;
        self.opened(&record, false)?;
        crate::profile::check(&record)?;
        check_arguments(&record, arguments)
    }
}

pub(crate) fn check_direct(record: &Record, arguments: Option<&[OsString]>) -> Result<()> {
    if record.target.game.is_example() {
        return Ok(());
    }
    let args = arguments.ok_or(Error::Setup("use tokenized game arguments"))?;
    let tokens = args.iter().map(|arg| arg.to_str().map(String::from)
        .ok_or(Error::Setup("invalid game argument"))).collect::<Result<Vec<_>>>()?;
    check_arguments(record, &tokens)
}

pub(crate) fn check_arguments(record: &Record, arguments: &[String]) -> Result<()> {
    let selected = record.target.game.requirements().select(arguments, Policy::Strict)?;
    match record.target.game.spec().textures {
        Some(TexturePolicy::Wuwa) => {
            wuwa::content(record, selected.tier.ok_or(Error::Blocked)?, Policy::Strict)?;
        }
        None => {}
    }
    Ok(())
}

pub(crate) struct ExternalOptions {
    pub graphics: GraphicsSelection,
    pub options: Vec<String>,
    pub content: Option<String>,
}

pub(crate) fn external(record: &Record, options: &[String]) -> Result<ExternalOptions> {
    let target = &record.target;
    if target.placement != Placement::GameLocal || !record.others.is_empty() {
        return Err(Error::Blocked);
    }
    match target.game.spec().external.ok_or(Error::Blocked)? {
        ExternalPolicy::WindowsWuwa => wuwa::external(record, options),
    }
}

#[cfg(test)]
mod tests {
    use crate::Game;

    #[test]
    fn route_is_case_insensitive_but_unambiguous() {
        let check = |args: &str| Game::Wuwa.requirements().validate(
            &args.split_whitespace().map(String::from).collect::<Vec<_>>(),
        );
        check("-DX12 -krqlv=HD -extra").unwrap();
        for arg in ["-krqlv", "-KRQLV=", "-krqlv=other", "-krqlv=hd=extra"] {
            assert!(check(&format!("-dx12 -krqlv=sd {arg}")).is_err());
            assert!(Game::Zzz.requirements().validate(&["-force-d3d12".into(), arg.into()]).is_err());
        }
        for args in ["-dx11 -dx12 -krqlv=hd", "-dx12", "-krqlv=hd", "-dx12 -krqlv=sd -krqlv=hd"] {
            assert!(check(args).is_err());
        }
        let zzz = Game::Zzz.requirements();
        zzz.validate(&["-force-d3d12".into()]).unwrap();
        for args in ["", "-dx12", "-force-d3d11", "-force-d3d12 -force-d3d11",
                     "-force-d3d12 -force-d3d12", "-force-d3d12 -krqlv=hd"] {
            let tokens = args.split_whitespace().map(String::from).collect::<Vec<_>>();
            assert!(zzz.validate(&tokens).is_err(), "{args}");
        }
    }
}
