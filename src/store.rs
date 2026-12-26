// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::Opened;
use crate::plan::Receipt;
use crate::release::Accepted;
use crate::transaction::Journal;
use crate::{Activity, Error, Game, Release, Result, Snapshot, Target, View, files, release};

/// A private per-user store. All cooperating clients must share this directory.
#[derive(Clone, Debug)]
pub struct Deployment {
    pub(crate) base: PathBuf,
}

/// A registration handle. Reopened and checked before every operation.
#[derive(Clone, Debug)]
pub struct Installation {
    pub(crate) store: Deployment,
    pub(crate) id: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Record {
    pub format: u32,
    pub epoch: String,
    #[serde(default)]
    pub others: Vec<Binding>,
    pub target: Target,
    pub identity: [u64; 2],
    pub view: View,
    pub current: Receipt,
    #[serde(default)]
    pub last_revision: Option<String>,
    pub pending: Option<Journal>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Binding {
    pub epoch: String,
    pub target: Target,
    pub view: View,
}

impl Record {
    pub(crate) fn load(store: &Deployment, key: &str) -> Result<Option<Self>> {
        let record: Option<Self> = files::record(&store.base, &format!("{key}.json"))?;
        if let Some(record) = &record {
            if record.format != 1 || files::fingerprint(&record.identity)? != key
                || !files::valid(&record.epoch, 48)
                || record.others.iter().any(|b| !files::valid(&b.epoch, 48)
                    || b.target.game != record.target.game || b.target.root != record.target.root) {
                return Err(Error::Record);
            }
            record.validate_placement()?;
        }
        Ok(record)
    }

    fn select(&mut self, epoch: &str) -> Result<()> {
        if self.epoch == epoch {
            return Ok(());
        }
        let entry = self.others.iter_mut().find(|e| e.epoch == epoch)
            .ok_or(Error::Setup("unknown or detached binding"))?;
        std::mem::swap(&mut self.epoch, &mut entry.epoch);
        std::mem::swap(&mut self.target, &mut entry.target);
        std::mem::swap(&mut self.view, &mut entry.view);
        Ok(())
    }

    pub fn bindings(&self, id: &str) -> Vec<String> {
        let mut ids = vec![id.to_string()];
        ids.extend(self.others.iter().map(|b| format!("{}{}", &id[..64], b.epoch)));
        ids.sort();
        ids
    }
}

/// Cached receipt and live activity. No installation files are read.
#[derive(Debug, Serialize)]
pub struct Status {
    /// Opaque installation ID.
    pub id: String,
    /// Registered profiles sharing this physical installation.
    pub bindings: Vec<String>,
    /// Last committed active and parked tools. Use inspection to verify them.
    pub addons: Vec<crate::Relocation>,
    /// An independent provider controls placement until explicit reclamation.
    pub external_owner: Option<String>,
    /// Approval of the most recent state-changing deployment, for lost response reconciliation.
    pub last_revision: Option<String>,
    /// Registered deployment strategy.
    pub placement: crate::Placement,
    /// Managed bundle reference, including disabled selections.
    pub runtime: Option<crate::Runtime>,
    /// Last committed version.
    pub release: Option<String>,
    /// Last committed generation.
    pub generation: u64,
    /// A transaction needs explicit reconciliation.
    pub recovery_required: bool,
    /// Activity from the supplied snapshot and durable reservations.
    pub activity: Activity,
    /// Specific pending handoff identity for explicit reconciliation after a crash.
    pub hold_revision: Option<String>,
    /// Launch options the owner must check against the actual profile.
    pub requirements: crate::Requirements,
    /// Last validated guest path selection.
    pub view: View,
}

impl Deployment {
    /// Use the platform's per-user Backline state directory.
    pub fn open_user() -> Result<Self> {
        #[cfg(windows)]
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")));
        Self::open(base.ok_or(Error::Setup("cannot locate user state"))?.join("backline"))
    }

    /// Open a trusted private state directory outside every game and prefix.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let base = files::state(path.as_ref())?;
        let cache = files::state(&base.join("objects"))?;
        if cache != base.join("objects") {
            return Err(Error::Record);
        }
        Ok(Self { base })
    }

    pub(crate) fn objects(&self) -> PathBuf {
        self.base.join("objects")
    }

    /// Bind one physical destination. Re-registering an identical selection is idempotent.
    pub fn register(&self, target: Target) -> Result<Installation> {
        let _lock = self.lock()?;
        self.idle(target.game)?;
        let opened = target.open(&self.base)?;
        let id = files::fingerprint(&opened.identity)?;
        let prior = Record::load(self, &id)?;
        let epoch = match &prior {
            Some(r) => {
                r.others.iter().find(|b| b.target == target).map_or(&r.epoch, |b| &b.epoch).clone()
            }
            None => files::token()?,
        };
        let binding = Installation { store: self.clone(), id: format!("{id}{epoch}") };
        if let Some(mut record) = prior {
            record.select(&binding.id[64..])?;
            if record.target != target || record.view != opened.view {
                return Err(Error::Setup("destination is already bound to another selection"));
            }
        } else {
            binding.save(&Record {
                format: 1, epoch, others: Vec::new(), target, identity: opened.identity, view: opened.view,
                current: Receipt::default(), last_revision: None, pending: None,
            })?;
        }
        Ok(binding)
    }

    /// Look up a registered target without inspecting its installation.
    pub fn target(&self, id: &str) -> Result<Installation> {
        if !files::valid(id, 112) {
            return Err(Error::Setup("invalid target ID"));
        }
        let binding = Installation { store: self.clone(), id: id.into() };
        binding.record()?;
        Ok(binding)
    }

    /// Accept a signed index from outside all protected roots. Even a withdrawal advances the floor.
    pub fn resolve(&self, game: Game, version: &str, directory: &Path) -> Result<Release> {
        if game == Game::Example {
            return Release::example(version);
        }
        let _lock = self.lock()?;
        self.idle(game)?;
        let dir = files::directory(&files::absolute(directory)?)?;
        let prior: Option<Accepted> = files::record(&self.base, "accepted.json")?;
        let (accepted, bytes, index) = release::accept(&dir, prior.as_ref())?;
        if prior.as_ref().is_none_or(|a| a.digest != accepted.digest) {
            files::cache(&self.objects(), &bytes[..], &accepted.digest, None)?;
            files::save(&self.base, "accepted.json", &accepted)?;
        }
        release::select(&index, game, version)
    }

    pub(crate) fn release(&self, game: Game, version: &str, installed: bool) -> Result<Release> {
        if game == Game::Example {
            return Release::example(version);
        }
        let index: Accepted = files::record(&self.base, "accepted.json")?
            .ok_or(Error::Release("resolve a signed release first"))?;
        if !files::valid(&index.digest, 64) {
            return Err(Error::Record);
        }
        let dir = files::directory(&self.objects())?;
        let bytes = files::read(&dir, &index.digest, files::INDEX_LIMIT)?;
        index.verify(&bytes, game, version, installed)
    }

    /// Which exact files still require acquisition? Cached bytes are checked, including length.
    pub fn missing(&self, game: Game, version: &str) -> Result<Vec<crate::Artifact>> {
        let _lock = self.lock_file("lock", false)?;
        let cache = files::directory(&self.objects())?;
        let mut missing = Vec::new();
        for entry in self.release(game, version, false)?.artifacts {
            if !cached(&cache, &entry)? {
                missing.push(entry);
            }
        }
        Ok(missing)
    }

    /// Import fixed artifact names after the caller has obtained the runtime and accepted its terms.
    pub fn stage(&self, game: Game, version: &str, directory: &Path) -> Result<Release> {
        self.stage_with_progress(game, version, directory, |_| true)
    }

    /// Cancel between artifacts. Completed imports remain available for the next attempt.
    pub fn stage_with_progress(
        &self, game: Game, version: &str, directory: &Path,
        mut proceed: impl FnMut(crate::Progress<'_>) -> bool,
    ) -> Result<Release> {
        let _lock = self.lock()?;
        self.idle(game)?;
        let release = self.release(game, version, false)?;
        let cache = files::directory(&self.objects())?;
        for (completed, entry) in release.artifacts.iter().enumerate() {
            if !proceed(crate::Progress { name: &entry.name, completed, total: release.artifacts.len() }) {
                return Err(Error::Cancelled);
            }
            if cached(&cache, entry)? {
                continue;
            }
            if game == Game::Example {
                files::cache(&self.objects(), version.as_bytes(), &entry.sha256, entry.size)?;
            } else {
                let dir = files::directory(&files::absolute(directory)?)?;
                let file = files::required(&dir, &entry.name)?;
                files::cache(&self.objects(), file, &entry.sha256, entry.size)?;
            }
        }
        Ok(release)
    }

    /// Export a fresh verified bundle for a caller who owns placement and removal.
    pub fn export(&self, game: Game, version: &str) -> Result<PathBuf> {
        let _lock = self.lock()?;
        self.idle(game)?;
        let release = self.release(game, version, false)?;
        let dir = tempfile::Builder::new().prefix("export-").tempdir_in(&self.base)?;
        self.write_bundle(dir.path(), &files::token()?, &release, |_| true)?;
        Ok(dir.keep())
    }
}

impl Installation {
    /// Persist this opaque ID in the caller's profile.
    pub fn id(&self) -> &str {
        &self.id
    }

    fn name(&self) -> String {
        format!("{}.json", &self.id[..64])
    }

    fn read(&self) -> Result<Option<Record>> {
        let mut record = Record::load(&self.store, &self.id[..64])?;
        if let Some(record) = &mut record {
            record.select(&self.id[64..])?;
        }
        Ok(record)
    }

    pub(crate) fn record(&self) -> Result<Record> {
        self.read()?.ok_or(Error::Setup("unknown target"))
    }

    pub(crate) fn save(&self, record: &Record) -> Result<()> {
        files::save(&self.store.base, &self.name(), record)
    }

    pub(crate) fn opened(&self, record: &Record, restoring: bool) -> Result<Opened> {
        self.store.idle(record.target.game)?;
        let opened = if restoring {
            let (dir, identity) = record.target.destination()?;
            Opened { dir, identity, view: record.view.clone() }
        } else {
            record.target.open(&self.store.base)?
        };
        if opened.identity != record.identity || opened.view != record.view {
            return Err(Error::Stale);
        }
        Ok(opened)
    }

    /// Read cached metadata with a shared process snapshot. Never grants permission to mutate.
    pub fn status(&self, snapshot: &Snapshot) -> Result<Status> {
        let record = self.record()?;
        let (activity, hold_revision) = self.store.activity(record.target.game, snapshot)?;
        Ok(Status {
            id: self.id.clone(),
            bindings: record.bindings(&self.id),
            addons: record.current.addons.into_values().collect(),
            external_owner: record.current.external.map(|x| x.owner),
            last_revision: record.last_revision,
            placement: record.target.placement,
            runtime: record.current.runtime,
            release: record.current.version,
            generation: record.current.generation,
            recovery_required: record.pending.is_some(),
            activity, hold_revision,
            requirements: record.target.game.requirements(),
            view: record.view,
        })
    }

    /// Attach another existing Proton prefix to the same deployment and rollback history.
    pub fn attach(&self, target: Target) -> Result<Self> {
        let _lock = self.store.lock()?;
        let mut record = self.record()?;
        if record.current.external.is_some() {
            return Err(Error::Blocked);
        }
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        if target.game != record.target.game || target.root != record.target.root || target.placement != record.target.placement {
            return Err(Error::Setup("select the same installation"));
        }
        self.store.idle(target.game)?;
        let opened = target.open(&self.store.base)?;
        let prefix = opened.view.prefix_identity;
        if opened.identity != record.identity || record.view.prefix_identity.is_none() || prefix.is_none()
            || record.view.prefix_identity == prefix || record.others.iter().any(|b| b.view.prefix_identity == prefix) {
            return Err(Error::Setup("select a distinct Proton prefix for this installation"));
        }
        let epoch = files::token()?;
        let id = format!("{}{}", &self.id[..64], epoch);
        record.others.push(Binding { epoch, target, view: opened.view });
        self.save(&record)?;
        Ok(Self { store: self.store.clone(), id })
    }

    /// Detach one profile. The last binding requires a clean installation.
    pub fn unregister(&self) -> Result<()> {
        let _lock = self.store.lock()?;
        let mut record = self.record()?;
        if record.current.external.is_some() {
            return Err(Error::Blocked);
        }
        self.store.idle(record.target.game)?;
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        if let Some(next) = record.others.pop() {
            record.epoch = next.epoch;
            record.target = next.target;
            record.view = next.view;
            return self.save(&record);
        }
        if !record.current.slots.is_empty() || record.current.version.is_some() {
            return Err(Error::Blocked);
        }
        std::fs::remove_file(self.store.base.join(self.name()))?;
        files::sync_path(&self.store.base)
    }
}

fn cached(cache: &cap_std::fs::Dir, entry: &crate::Artifact) -> Result<bool> {
    if let Some((hash, size)) = files::content(cache, &entry.sha256)? && hash == entry.sha256 {
        entry.check_size(size)?;
        return Ok(true);
    }
    Ok(false)
}
