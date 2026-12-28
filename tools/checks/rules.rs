// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Checks this repository against the rules of CLAUDE.md that a machine can check.
//! `tools/checks.py` checks its dependencies, the library target and the links.

use metronome::{crates, docs, rule, sources, Check, Fault, Rule};

// Limit each guide to one focused topic. Metronome counts prose outside code blocks.
const MAX_DOC_PROSE_CHARS: usize = 24_000;
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn file_lines() -> Rule<'static> {
    rule("file-lines", "split the file by subject", |repo| {
        let long = repo.files(&[".rs"]).map(|(at, text)| (at, text.lines().count())).filter(|(_, lines)| *lines > 500);
        long.map(|(at, lines)| Fault::at(at, format!("{lines} lines, over 500")).weighing(lines)).collect()
    })
}

fn header() -> Rule<'static> {
    rule("header", "begin the file with the two SPDX lines of the others", |repo| {
        let headed = |text: &str| {
            let mut lines = text.lines();
            let owner = lines.next().and_then(|line| line.strip_prefix("// SPDX-FileCopyrightText: ")?.strip_suffix(" stringwright"));
            owner.is_some_and(|year| year.len() == 4 && year.parse::<u16>().is_ok()) && lines.next() == Some("// SPDX-License-Identifier: GPL-3.0-or-later")
        };
        repo.files(&[".rs"]).filter(|(_, text)| !headed(text)).map(|(at, _)| Fault::at(at, "does not begin with its header")).collect()
    })
}

fn os_calls() -> Rule<'static> {
    rule("os-call", "move it to a `files` module", |repo| {
        let shared = repo.lines(&[".rs"]).filter(|line| line.path.starts_with("src/") && !line.path.ends_with("/files.rs"));
        shared.filter(|line| line.text.contains("std::os::") || line.text.contains("windows_sys::")).map(|line| line.fault("calls the OS")).collect()
    })
}

fn opens_unsafe(line: &str) -> bool {
    let block = |at: usize| !line[..at].ends_with(|c: char| c.is_alphanumeric() || c == '_') && line[at + "unsafe".len()..].trim_start().starts_with('{');
    line.match_indices("unsafe").any(|(at, _)| block(at))
}

fn no_unsafe() -> Rule<'static> {
    rule("unsafe", "write it in safe code", |repo| {
        let shipped = repo.lines(&[".rs"]).filter(|line| line.path.starts_with("src/"));
        shipped.filter(|line| opens_unsafe(line.text) || line.text.contains("allow(unsafe_code)")).map(|line| line.fault("is unsafe")).collect()
    })
}

fn indexed() -> Rule<'static> {
    rule("doc-index", "add a row for the doc to DECISIONS.md", |repo| {
        let index = repo.text("DECISIONS.md");
        let docs = repo.files(&[".md"]).filter(|(at, _)| *at != "DECISIONS.md" && (!at.contains('/') || at.starts_with("docs/")));
        docs.filter(|(at, _)| !index.contains(&format!("({at})"))).map(|(at, _)| Fault::at(at, "has no row in DECISIONS.md")).collect()
    })
}

#[test]
fn the_repository_holds_its_rules() {
    Check::new(ROOT, "tools/checks")
        .rule(crates::order(&["."]))
        .rule(file_lines())
        .rule(header())
        .rule(sources::catch_all_names())
        .rule(os_calls())
        .rule(no_unsafe())
        .rule(indexed())
        .rule(docs::size(MAX_DOC_PROSE_CHARS))
        .hold();
}
