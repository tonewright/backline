// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::{self, Write};

use cap_std::fs::Dir;
use memchr::memmem;

use super::{Slot, Tool};
use crate::{Error, Result, files};

const WORDS: [&str; 6] = ["ReShade", "ReShadeRegisterAddon", "OptiScaler", "Overtone", "SpecialK", "Special K"];

struct Scan {
    found: [bool; WORDS.len()],
    wide: [Vec<u8>; WORDS.len()],
    window: Vec<u8>,
}

impl Scan {
    fn new() -> Self {
        Self {
            found: [false; WORDS.len()],
            wide: WORDS.map(|word| word.encode_utf16().flat_map(u16::to_le_bytes).collect()),
            window: Vec::new(),
        }
    }

    fn tool(&self) -> Option<Tool> {
        match self.found {
            [_, _, _, true, _, _] | [_, _, _, _, true, _] | [_, _, _, _, _, true] => None,
            [true, _, false, ..] => Some(Tool::Reshade),
            [_, false, true, ..] => Some(Tool::Optiscaler),
            _ => None,
        }
    }
}

impl Write for Scan {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.window.extend_from_slice(bytes);
        for (i, word) in WORDS.iter().enumerate() {
            self.found[i] = self.found[i] || memmem::find(&self.window, word.as_bytes()).is_some()
                || memmem::find(&self.window, &self.wide[i]).is_some();
        }
        let keep = self.wide.iter().map(Vec::len).max().unwrap_or_default();
        self.window.drain(..self.window.len().saturating_sub(keep));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub(super) fn identify(dir: &Dir, slot: Slot, expected: &str) -> Result<Option<Tool>> {
    let source = files::required(dir, slot.name())?;
    if source.metadata()?.len() > 128 * 1024 * 1024 {
        return Err(Error::Blocked);
    }
    let mut scan = Scan::new();
    if files::transfer(source, &mut scan)?.0 != expected {
        return Err(Error::Stale);
    }
    Ok(scan.tool())
}

#[test]
fn ambiguity_and_wide_split_markers() {
    let mut scan = Scan::new();
    for byte in "ReShade".encode_utf16().flat_map(u16::to_le_bytes) {
        scan.write_all(&[byte]).unwrap();
    }
    assert_eq!(scan.tool(), Some(Tool::Reshade));
    scan.write_all(b"Special K").unwrap();
    assert_eq!(scan.tool(), None);
}
