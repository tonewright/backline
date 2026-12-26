// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use cap_fs_ext::DirExt;
use cap_std::fs::Dir;

use crate::{Error, Game, Installation, Requirements, Result, files};

impl Requirements {
    /// Validate already tokenized, effective game arguments. No shell parsing or argument rewriting.
    pub fn validate(&self, arguments: &[String]) -> Result<()> {
        let mut graphics = 0;
        let mut tiers = 0;
        for arg in arguments {
            let has = |options: &[&str]| options.iter().any(|option| option.eq_ignore_ascii_case(arg));
            if has(self.incompatible) {
                return Err(Error::Setup("incompatible graphics option"));
            }
            graphics += usize::from(has(self.graphics));
            if has(self.tiers) {
                tiers += 1;
            } else if arg.split('=').next().is_some_and(|s| s.eq_ignore_ascii_case("-krqlv")) {
                return Err(Error::Setup("unknown texture tier"));
            }
        }
        if graphics != usize::from(!self.graphics.is_empty()) || tiers != usize::from(!self.tiers.is_empty()) {
            return Err(Error::Setup("check the graphics and texture tier options"));
        }
        Ok(())
    }
}

impl Installation {
    /// Check the caller's effective arguments, installed tier and runtime paths while idle.
    /// This does not reserve a start or prove that a launcher honors these arguments.
    pub fn preflight(&self, arguments: &[String]) -> Result<()> {
        let (_locks, record) = self.access(crate::access::Mode::Review)?;
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        self.opened(&record, false)?;
        crate::profile::check(&record)?;
        check_arguments(&record, arguments)
    }
}

pub(crate) fn check_arguments(record: &crate::store::Record, arguments: &[String]) -> Result<()> {
    record.target.game.requirements().validate(arguments)?;
    if record.target.game == Game::Wuwa {
        for folder in ["HD", "UHD"] {
            let flag = format!("-krqlv={folder}");
            if arguments.iter().any(|arg| arg.eq_ignore_ascii_case(&flag)) {
                let root = files::directory(&files::absolute(&record.target.root)?)?;
                return tier(&root, folder);
            }
        }
    }
    Ok(())
}

fn tier(root: &Dir, folder: &str) -> Result<()> {
    root.open_dir_nofollow("Client")?.open_dir_nofollow("Content")
        .and_then(|dir| dir.open_dir_nofollow(folder))
        .map_err(|_| Error::Setup("selected texture tier is unavailable"))?;
    let name = "launcherDownloadConfig.json";
    let Some(file) = files::open(root, name)? else { return Ok(()) };
    let bytes = files::read_bounded(file, 1024 * 1024)?;
    let listing: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|_| Error::Setup("cannot read the launcher's texture versions"))?;
    let version = |key: &str| -> Option<[u32; 3]> {
        let value = listing["bundles"][key]["version"].as_str()?;
        let mut words = value.split('.');
        let mut read = || words.next()?.parse().ok();
        let tuple = [read()?, read()?, read()?];
        words.next().is_none().then_some(tuple)
    };
    let other = if folder == "HD" { "UHD" } else { "HD" };
    if let (Some(a), Some(b)) = (version(folder), version(other)) && a < b {
        return Err(Error::Setup("update this texture tier in the game's launcher"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn route_is_case_insensitive_but_unambiguous() {
        let check = |args: &str| Game::Wuwa.requirements().validate(
            &args.split_whitespace().map(String::from).collect::<Vec<_>>(),
        );
        check("-DX12 -krqlv=HD -extra").unwrap();
        for args in ["-dx11 -dx12 -krqlv=hd", "-dx12", "-krqlv=hd", "-dx12 -krqlv=sd -krqlv=hd"] {
            assert!(check(args).is_err());
        }
        Game::Zzz.requirements().validate(&["-force-d3d12".into()]).unwrap();
    }

    #[test]
    fn tier_needs_a_folder_and_must_not_be_behind() {
        let temp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(temp.path().join("Client/Content/HD")).unwrap();
        let root = files::directory(temp.path()).unwrap();
        tier(&root, "HD").unwrap();
        assert!(tier(&root, "UHD").is_err());
        std::fs::write(temp.path().join("launcherDownloadConfig.json"),
            r#"{"bundles":{"HD":{"version":"1.9.9"},"UHD":{"version":"1.10.0"}}}"#).unwrap();
        assert!(tier(&root, "HD").is_err());
    }
}
