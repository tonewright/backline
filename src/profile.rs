// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::io::{self, Read, Write};
use std::path::PathBuf;

use cap_fs_ext::{DirExt, MetadataExt};
use cap_std::fs::Dir;
use serde::{Deserialize, Serialize};

use crate::store::Record;
use crate::{Error, Game, Installation, Result, files};

const LIMIT: usize = 1024 * 1024;

/// Separate, explicitly approved edits. Deployment never silently changes a preference.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Edit {
    /// Set Install and Library in the selected runtime profile.
    Paths,
    /// Record the content build and executable link determined by the product while idle.
    Build {
        /// Big-endian bytes of the game's build identifier.
        content: [u8; 8],
        /// Big-endian bytes of its executable identifier.
        link: [u8; 8],
    },
    /// Add the title's tagged console setting unless a player has set the key.
    Console,
    /// Remove only the unchanged tagged console setting.
    RemoveConsole,
}

impl Edit {
    fn runtime(self) -> bool {
        matches!(self, Self::Paths | Self::Build { .. })
    }
}

/// Settings preview. Other fields, including pasted keys, never enter the response.
#[derive(Debug, Serialize)]
pub struct SettingsPlan {
    /// Registrations affected by this edit.
    pub bindings: Vec<String>,
    /// Edit requested by the caller.
    pub edit: Edit,
    /// Fixed destination basename.
    pub file: &'static str,
    /// Whether a replacement is necessary.
    pub changed: bool,
    /// Approval for these exact inputs.
    pub revision: String,
}

struct Document {
    parent: Dir,
    folder: &'static str,
    file: &'static str,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}

impl Installation {
    /// Preview a preserving edit at the profile's actual runtime location.
    pub fn settings(&self, edit: Edit) -> Result<SettingsPlan> {
        let (_locks, record) = self.access(crate::access::Mode::Review)?;
        Ok(self.document(&record, edit)?.0)
    }

    /// Recompute and apply the reviewed edit. No other settings files are changed.
    pub fn configure(&self, edit: Edit, revision: &str) -> Result<bool> {
        // Native targets and different titles in a prefix can share one settings file.
        let mode = if edit.runtime() { crate::access::Mode::Registry } else { crate::access::Mode::Write };
        let (_locks, record) = self.access(mode)?;
        if edit.runtime() {
            self.profile_idle()?;
        }
        let (plan, doc) = self.document(&record, edit)?;
        if plan.revision != revision {
            return Err(Error::Stale);
        }
        if !plan.changed {
            return Ok(false);
        }
        let game = record.target.game;
        self.store.idle(game)?;
        record.recheck_custody()?;
        let dir = match doc.parent.open_dir_nofollow(doc.folder) {
            Ok(dir) => dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound && edit != Edit::RemoveConsole => {
                doc.parent.create_dir(doc.folder)?;
                files::sync(&doc.parent)?;
                doc.parent.open_dir_nofollow(doc.folder)?
            }
            Err(e) => return Err(e.into()),
        };
        let temp = format!(".backline-{}.tmp", files::token()?);
        let mut file = files::private_temp(&dir, &temp)?;
        let write = || -> Result<()> {
            file.write_all(&doc.after)?;
            file.sync_all()?;
            drop(file);
            if edit.runtime() {
                self.profile_idle()?;
            } else {
                self.store.idle(game)?;
            }
            if read(&dir, doc.file)? != doc.before {
                return Err(Error::Stale);
            }
            record.recheck_custody()?;
            dir.rename(&temp, &dir, doc.file)?;
            files::sync(&dir)
        };
        if let Err(e) = write() {
            if self.store.idle(game).is_ok() {
                let _ = dir.remove_file(&temp);
            }
            return Err(e);
        }
        Ok(true)
    }

    fn profile_idle(&self) -> Result<()> {
        let snapshot = crate::Snapshot::capture();
        self.store.check_idle(Game::Wuwa, &snapshot)?;
        self.store.check_idle(Game::Zzz, &snapshot)
    }

    fn document(&self, record: &Record, edit: Edit) -> Result<(SettingsPlan, Document)> {
        if record.current.external.is_some() {
            return Err(Error::Blocked);
        }
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        let opened = self.opened(record, edit == Edit::RemoveConsole)?;
        if !edit.runtime() && record.target.game == Game::Wuwa && record.current.version.is_none()
            && (record.claiming() || !crate::graphics::occupants(&opened.dir)?.is_empty()) {
            return Err(Error::HandoffRequired);
        }
        let doc = document(record, edit)?;
        let meta = doc.parent.dir_metadata()?;
        let bindings = if edit.runtime() { vec![self.id().into()] } else { record.bindings(self.id()) };
        let revision = files::fingerprint(&(&bindings, self.id(), edit, meta.dev(), meta.ino(),
            doc.before.as_deref().map(files::hash), files::hash(&doc.after)))?;
        let revision = record.bind_custody(revision)?;
        let changed = doc.before.as_deref().unwrap_or_default() != doc.after;
        Ok((SettingsPlan { bindings, edit, file: doc.file, changed, revision }, doc))
    }
}

pub(crate) fn check(record: &Record) -> Result<()> {
    if record.target.game != Game::Example {
        checked(record)?;
    }
    Ok(())
}

fn checked(record: &Record) -> Result<Document> {
    let doc = document(record, Edit::Paths)?;
    if doc.before.as_ref() != Some(&doc.after) {
        return Err(Error::Setup("review and configure the runtime profile before Play"));
    }
    Ok(doc)
}

pub(crate) fn revision(record: &Record) -> Result<String> {
    let doc = checked(record)?;
    let parent = doc.parent.dir_metadata()?;
    files::fingerprint(&(parent.dev(), parent.ino(), files::hash(&doc.after)))
}

fn roaming(record: &Record) -> Result<PathBuf> {
    if let Some(path) = &record.view.roaming {
        return Ok(path.clone());
    }
    if let Some(home) = std::env::var_os("OVERTONE_HOME").filter(|p| !p.is_empty()) {
        return Ok(PathBuf::from(home).join("Roaming"));
    }
    #[cfg(windows)]
    return Ok(prelude_launch::roaming()?);
    #[cfg(not(windows))]
    Err(Error::Setup("select a Proton profile"))
}

fn read(dir: &Dir, name: &str) -> Result<Option<Vec<u8>>> {
    let Some(file) = files::open(dir, name)? else { return Ok(None) };
    let mut bytes = Vec::new();
    file.take(LIMIT as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > LIMIT {
        return Err(Error::Record);
    }
    Ok(Some(bytes))
}

fn document(record: &Record, edit: Edit) -> Result<Document> {
    if !edit.runtime() && record.target.placement != crate::Placement::GameLocal {
        return Err(Error::Blocked);
    }
    let section = match record.target.game {
        Game::Wuwa => "Game.wuwa",
        Game::Zzz => "Game.zzz",
        Game::Example => return Err(Error::Setup("the example has no runtime settings")),
    };
    let root = files::absolute(&record.target.root)?;
    let (parent, folder, file) = if edit.runtime() {
        let base = files::absolute(&roaming(record)?)?;
        let settings = base.join("Overtone");
        let library = &record.view.library_host;
        if settings.starts_with(&root) || root.starts_with(&settings)
            || settings.starts_with(library) || library.starts_with(&settings) {
            return Err(Error::Setup("profile overlaps the game or library"));
        }
        (files::directory(&base)?, "Overtone", "settings.ini")
    } else if record.target.game == Game::Wuwa {
        (files::directory(&root)?.open_dir_nofollow("Client")?, "Config", "UserEngine.ini")
    } else {
        return Err(Error::Setup("no console setting for this title"));
    };
    let before = match parent.open_dir_nofollow(folder) {
        Ok(dir) => read(&dir, file)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    let after = update(before.as_deref().unwrap_or_default(), edit, section, &record.view.root, &record.view.library)?;
    Ok(Document { parent, folder, file, before, after })
}

fn update(input: &[u8], edit: Edit, section: &str, root: &str, library: &str) -> Result<Vec<u8>> {
    let invalid = || Error::Setup("unsupported settings encoding or path");
    let wide = input.starts_with(&[255, 254]);
    let mut text = if wide {
        if edit.runtime() || !input.len().is_multiple_of(2) {
            return Err(invalid());
        }
        let words: Vec<_> = input.chunks_exact(2).map(|p| u16::from_le_bytes([p[0], p[1]])).collect();
        String::from_utf16(&words).map_err(|_| invalid())?
    } else {
        std::str::from_utf8(input).map_err(|_| invalid())?.to_owned()
    };
    if text.contains('\0') {
        return Err(invalid());
    }
    if let Edit::Build { content, link } = edit {
        let value = format!("{} {}", hex::encode(content), hex::encode(link));
        if update(input, Edit::Paths, section, root, library)? != input {
            return Err(Error::Setup("configure the selected paths before recording a build"));
        }
        text = set(&text, section, "Build", &value)?;
    } else if edit == Edit::Paths {
        text = validate(&text, section, library)?;
        for (key, value) in [("Install", root), ("Library", library)] {
            if value.is_empty() || value.contains(['\r', '\n', '\0']) || value.trim() != value {
                return Err(invalid());
            }
            text = set(&text, section, key, value)?;
        }
    } else {
        text = console(&text, edit);
    }
    let bytes: Vec<u8> = if wide {
        text.encode_utf16().flat_map(u16::to_le_bytes).collect()
    } else {
        text.into_bytes()
    };
    if bytes.len() > LIMIT {
        return Err(invalid());
    }
    Ok(bytes)
}

fn lines(text: &str) -> (&str, &str, &str) {
    let body = text.strip_prefix('\u{feff}').unwrap_or(text);
    let ending = if body.contains("\r\n") { "\r\n" } else { "\n" };
    (&text[..text.len() - body.len()], body, ending)
}

fn validate(text: &str, section: &str, library: &str) -> Result<String> {
    let (bom, body, _) = lines(text);
    let mut current = "";
    let mut same = false;
    let mut without_consent = String::from(bom);
    for line in body.split_inclusive('\n') {
        let row = line.trim();
        if let Some(header) = row.strip_prefix('[') {
            current = header.strip_suffix(']').filter(|s| !s.contains(']') && *s == s.trim())
                .ok_or(Error::Setup("invalid settings section"))?;
        } else if let Some((key, value)) = row.split_once('=') {
            if current.eq_ignore_ascii_case("Overtone") && key.trim().eq_ignore_ascii_case("Settings")
                && !matches!(value.trim().parse::<u32>(), Ok(0..=3)) {
                return Err(Error::Setup("unsupported settings version"));
            }
            if current.eq_ignore_ascii_case(section) {
                if key.trim().eq_ignore_ascii_case("Library") {
                    same = value.trim() == library;
                }
                if key.trim().eq_ignore_ascii_case("Organize") {
                    continue;
                }
            }
        }
        without_consent.push_str(line);
    }
    Ok(if same { text.into() } else { without_consent })
}

fn set(text: &str, section: &str, key: &str, value: &str) -> Result<String> {
    let (bom, body, nl) = lines(text);
    let mut result = String::from(bom);
    let mut inside = false;
    let mut insert = None;
    let mut found = false;
    for line in body.split_inclusive('\n') {
        let stripped = line.trim();
        if let Some(header) = stripped.strip_prefix('[') {
            inside = header.split(']').next().unwrap_or("").trim().eq_ignore_ascii_case(section);
            if inside {
                insert = Some(result.len() + line.len());
            }
        }
        if inside && let Some((name, old)) = line.split_once('=') && name.trim().eq_ignore_ascii_case(key) {
            if found {
                return Err(Error::Setup("duplicate runtime profile key"));
            }
            found = true;
            if old.trim() != value {
                result.push_str(name);
                result.push('=');
                result.push_str(value);
                result.push_str(&line[line.trim_end_matches(['\r', '\n']).len()..]);
                continue;
            }
        }
        result.push_str(line);
    }
    if !found {
        let at = insert.unwrap_or(result.len());
        let mut added = String::new();
        if at > bom.len() && !result[..at].ends_with('\n') {
            added.push_str(nl);
        }
        if insert.is_none() {
            added.push_str(&format!("[{section}]{nl}"));
        }
        added.push_str(&format!("{key}={value}{nl}"));
        result.insert_str(at, &added);
    }
    Ok(result)
}

fn console(text: &str, edit: Edit) -> String {
    const TAG: &str = "; Overtone: faces under ray tracing";
    const KEY: &str = "r.MorphTarget.Mode";
    let (bom, body, nl) = lines(text);
    let mut out = String::from(bom);
    let mut inside = false;
    let mut exists = false;
    let mut insert = None;
    let mut rows = body.split_inclusive('\n').peekable();
    while let Some(line) = rows.next() {
        if line.trim().starts_with('[') {
            inside = line.trim().eq_ignore_ascii_case("[ConsoleVariables]");
            if inside {
                insert = Some(out.len() + line.len());
            }
        }
        if edit == Edit::RemoveConsole && inside && line.trim_end_matches(['\r', '\n']) == TAG
            && rows.peek().is_some_and(|s| s.trim_end_matches(['\r', '\n']) == "r.MorphTarget.Mode=1") {
            rows.next();
            continue;
        }
        exists |= line.split_once('=').is_some_and(|(k, _)| k.trim().trim_start_matches(['+', '-', '.', '!']).eq_ignore_ascii_case(KEY));
        out.push_str(line);
    }
    if edit == Edit::Console && !exists {
        let at = insert.unwrap_or(out.len());
        let separator = if at > bom.len() && !out[..at].ends_with('\n') { nl } else { "" };
        let header = if insert.is_some() { String::new() } else { format!("[ConsoleVariables]{nl}") };
        out.insert_str(at, &format!("{separator}{header}{TAG}{nl}{KEY}=1{nl}"));
    }
    out
}

#[cfg(test)]
mod tests;
