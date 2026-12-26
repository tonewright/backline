// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use crate::release::Accepted;
use crate::{Deployment, Error, Game, Placement, Release, Result, RuntimeLayout, files, release};

/// Acquisition policy for one game. No store lock is held between operations.
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    pub(crate) store: &'a Deployment,
    pub(crate) game: Game,
    layout: Option<RuntimeLayout>,
}

impl Deployment {
    /// Select an explicit game-local layout, or None for the original release policy.
    pub fn source(&self, game: Game, layout: Option<RuntimeLayout>) -> Result<Source<'_>> {
        if layout.is_some_and(|l| !game.runtime_layouts(Placement::GameLocal).contains(&l)) {
            return Err(Error::Setup("unsupported runtime layout"));
        }
        Ok(Source { store: self, game, layout })
    }

    pub(crate) fn release(&self, game: Game, version: &str, installed: bool) -> Result<Release> {
        self.source(game, None)?.release(version, installed)
    }

    /// Accept a signed index and select the default runtime.
    pub fn resolve(&self, game: Game, version: &str, directory: &Path) -> Result<Release> {
        self.source(game, None)?.resolve(version, directory)
    }

    /// List missing artifacts for the default runtime.
    pub fn missing(&self, game: Game, version: &str) -> Result<Vec<crate::Artifact>> {
        self.source(game, None)?.missing(version)
    }

    /// Import the default runtime from a caller-owned directory.
    pub fn stage(&self, game: Game, version: &str, directory: &Path) -> Result<Release> {
        self.source(game, None)?.stage(version, directory)
    }

    /// Stage the default runtime with cancellation between files.
    pub fn stage_with_progress(
        &self, game: Game, version: &str, directory: &Path, proceed: impl FnMut(crate::Progress<'_>) -> bool,
    ) -> Result<Release> {
        self.source(game, None)?.stage_with_progress(version, directory, proceed)
    }
}

impl Source<'_> {
    /// Accept a signed index from outside all protected roots. Even a withdrawal advances the floor.
    pub fn resolve(&self, version: &str, directory: &Path) -> Result<Release> {
        if self.game == Game::Example {
            return Release::example(version);
        }
        let _lock = self.store.lock()?;
        self.store.idle(self.game)?;
        let dir = files::directory(&files::absolute(directory)?)?;
        let prior: Option<Accepted> = files::record(&self.store.base, "accepted.json")?;
        let (accepted, bytes, index) = release::accept(&dir, prior.as_ref())?;
        if prior.as_ref().is_none_or(|a| a.digest != accepted.digest) {
            files::cache(&self.store.objects(), &bytes[..], &accepted.digest, None)?;
            files::save(&self.store.base, "accepted.json", &accepted)?;
        }
        release::select(&index, self.game, version, self.layout)
    }

    pub(crate) fn index(&self, installed: bool) -> Result<release::Index> {
        let index: Accepted = files::record(&self.store.base, "accepted.json")?
            .ok_or(Error::Release("resolve a signed release first"))?;
        if !files::valid(&index.digest, 64) {
            return Err(Error::Record);
        }
        let dir = files::directory(&self.store.objects())?;
        let bytes = files::read(&dir, &index.digest, files::INDEX_LIMIT)?;
        index.verify(&bytes, installed)
    }

    pub(crate) fn release(&self, version: &str, installed: bool) -> Result<Release> {
        if self.game == Game::Example {
            return Release::example(version);
        }
        release::select(&self.index(installed)?, self.game, version, self.layout)
    }

    /// Which exact files still require acquisition? Cached bytes are checked, including length.
    pub fn missing(&self, version: &str) -> Result<Vec<crate::Artifact>> {
        let _lock = self.store.lock_file("lock", false)?;
        let cache = files::directory(&self.store.objects())?;
        let mut missing = Vec::new();
        for entry in self.release(version, false)?.artifacts {
            if !cached(&cache, &entry)? {
                missing.push(entry);
            }
        }
        Ok(missing)
    }

    /// Import fixed artifact names after the caller has obtained the runtime and accepted its terms.
    pub fn stage(&self, version: &str, directory: &Path) -> Result<Release> {
        self.stage_with_progress(version, directory, |_| true)
    }

    /// Cancel between artifacts. Completed imports remain available for the next attempt.
    pub fn stage_with_progress(
        &self, version: &str, directory: &Path,
        mut proceed: impl FnMut(crate::Progress<'_>) -> bool,
    ) -> Result<Release> {
        let _lock = self.store.lock()?;
        self.store.idle(self.game)?;
        let release = self.release(version, false)?;
        let cache = files::directory(&self.store.objects())?;
        let mut input = None;
        for (completed, entry) in release.artifacts.iter().enumerate() {
            if !proceed(crate::Progress { name: &entry.name, completed, total: release.artifacts.len() }) {
                return Err(Error::Cancelled);
            }
            if cached(&cache, entry)? {
                continue;
            }
            if self.game == Game::Example {
                files::cache(&self.store.objects(), version.as_bytes(), &entry.sha256, entry.size)?;
            } else {
                let dir = match &input {
                    Some(dir) => dir,
                    None => input.insert(files::directory(&files::absolute(directory)?)?),
                };
                let file = files::required(dir, &entry.name)?;
                files::cache(&self.store.objects(), file, &entry.sha256, entry.size)?;
            }
        }
        Ok(release)
    }
}

fn cached(cache: &cap_std::fs::Dir, entry: &crate::Artifact) -> Result<bool> {
    if let Some((hash, size)) = files::content(cache, &entry.sha256)? && hash == entry.sha256 {
        entry.check_size(size)?;
        return Ok(true);
    }
    Ok(false)
}
