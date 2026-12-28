// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn edit(input: &[u8], action: Edit) -> Result<Vec<u8>> {
    update(input, action, "Game.wuwa", "G:\\Game", "G:\\Mods")
}

#[test]
fn only_selected_paths_and_old_library_consent_change() {
    let input = "\u{feff}[Overtone]\r\nSettings=3\r\n[Game.zzz]\r\nOrganize=1\r\n[Game.wuwa]\r\nKeys=private\r\nOrganize=1\r\nLibrary=old\r\n";
    let paths = edit(input.as_bytes(), Edit::Paths).unwrap();
    let text = std::str::from_utf8(&paths).unwrap();
    assert!(text.starts_with(input.split("[Game.wuwa]").next().unwrap()));
    assert!(text.contains("Keys=private\r\nLibrary=G:\\Mods\r\n"));
    assert_eq!(text.matches("Organize=").count(), 1);
    assert_eq!(paths, edit(&paths, Edit::Paths).unwrap());
    let build = Edit::Build { content: [0; 8], link: [255; 8] };
    let result = String::from_utf8(edit(&paths, build).unwrap()).unwrap();
    assert!(result.contains("Build=0000000000000000 ffffffffffffffff\r\n"));
    let consent = format!("{text}Organize=1\r\n");
    assert_eq!(consent.as_bytes(), edit(consent.as_bytes(), Edit::Paths).unwrap());
}

#[test]
fn settings_reader_accepts_the_pinned_version_and_older_files() {
    let pins: std::collections::BTreeMap<String, u32> =
        toml::from_str(include_str!("../contracts.toml")).unwrap();
    assert_eq!(pins["settings"], MAX_SETTINGS_VERSION);
    for version in 0..=MAX_SETTINGS_VERSION {
        let input = format!("[Overtone]\nSettings={version}\n");
        assert!(edit(input.as_bytes(), Edit::Paths).is_ok());
    }
}

#[test]
fn incompatible_documents_never_become_ready() {
    for input in ["[Overtone]\nSettings=4", "[Game.wuwa\n", "[Game.wuwa]junk",
                  "[Game.wuwa]\nInstall=a\nInstall=b\n"] {
        assert!(edit(input.as_bytes(), Edit::Paths).is_err());
    }
    assert!(edit(UTF16_LE_BOM, Edit::Paths).is_err());
    assert!(edit(&vec![b'x'; LIMIT], Edit::Paths).is_err());
}

#[test]
fn tagged_console_respects_user_overrides_and_encoding() {
    let original = "\u{feff}[ConsoleVariables]\r\n; keep\r\n[Other]\r\n";
    let bytes: Vec<_> = original.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let changed = edit(&bytes, Edit::Console).unwrap();
    assert_ne!(bytes, changed);
    assert_eq!(changed, edit(&changed, Edit::Console).unwrap());
    assert_eq!(bytes, edit(&changed, Edit::RemoveConsole).unwrap());
    let own = b"[ConsoleVariables]\nr.MorphTarget.Mode=0";
    assert_eq!(own.as_slice(), edit(own, Edit::Console).unwrap());
    let changed = console("", Edit::Console).replace("Mode=1", "Mode=2");
    assert_eq!(changed, console(&changed, Edit::RemoveConsole));
}
