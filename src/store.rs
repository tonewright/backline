// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::catalog::Opened;
use crate::plan::Receipt;
use crate::transaction::Journal;
use crate::{Activity, Error, Game, Result, Snapshot, Target, View, files};

// A binding ID concatenates the physical directory's SHA-256 key and its registration epoch.
const INSTALLATION_ID_LEN: usize = files::SHA256_HEX_LEN + files::TOKEN_HEX_LEN;

pub(crate) fn split_id(id: &str) -> Option<(&str, &str)> {
    files::valid_hex(id, INSTALLATION_ID_LEN).then(|| id.split_at(files::SHA256_HEX_LEN))
}

/// A private per-user store. All cooperating clients must share this directory.
#[derive(Clone, Debug)]
pub struct Deployment {
    pub(crate) base: PathBuf,
    user_store: Option<PathBuf>,
    pub(crate) development: Option<std::sync::Arc<crate::DevelopmentBuild>>,
}

/// A registration handle. Reopened and checked before every operation.
#[derive(Clone, Debug)]
pub struct Installation {
    pub(crate) store: Deployment,
    pub(crate) id: String,
    pub(crate) game: Game,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quarantine: Option<crate::retirement::Quarantine>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Binding {
    pub epoch: String,
    pub target: Target,
    pub view: View,
}

impl Record {
    pub(crate) fn require_settled(&self) -> Result<()> {
        if self.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        Ok(())
    }

    pub(crate) fn load(store: &Deployment, key: &str) -> Result<Option<Self>> {
        let record: Option<Self> = files::record(&store.base, &format!("{key}.json"))?;
        if let Some(record) = &record {
            if files::fingerprint(&record.identity)? != key
                || !files::valid_token(&record.epoch)
                || record.quarantine.as_ref().is_some_and(|q| !files::valid_digest(&q.revision)
                    || q.replacement == record.identity || !record.target.supports_replacement_review()
                    || record.pending.is_some())
                || record.others.iter().any(|b| !files::valid_token(&b.epoch)
                    || b.target.game != record.target.game || b.target.root != record.target.root) {
                return Err(Error::Record);
            }
            record.validate_placement()?;
            record.validate_layout()?;
            if let Some(journal) = &record.pending {
                journal.check_origins(record)?;
            }
        }
        Ok(record)
    }

    pub(crate) fn select(&mut self, epoch: &str) -> Result<()> {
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
        let key = &id[..files::SHA256_HEX_LEN];
        ids.extend(self.others.iter().map(|b| format!("{key}{}", b.epoch)));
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
    /// Approval of the most recent state-changing deployment, for lost response reconciliation.
    pub last_revision: Option<String>,
    /// Registered deployment strategy.
    pub placement: crate::Placement,
    /// Managed bundle reference, including disabled selections.
    pub runtime: Option<crate::Runtime>,
    /// Selected game-local layout, including the default for legacy receipts.
    pub layout: Option<crate::RuntimeLayout>,
    /// Last committed version.
    pub release: Option<String>,
    /// Active development identity. Mutually exclusive with a signed release.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub development: Option<crate::DevelopmentId>,
    /// Last committed generation.
    pub generation: u64,
    /// A quarantined receipt protects the old identity and cannot deploy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub retired_revision: Option<String>,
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
        Self::open(Self::user_path()?)
    }

    pub(crate) fn user_path() -> Result<PathBuf> {
        #[cfg(windows)]
        let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let base = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".local/state")));
        Ok(base.ok_or(Error::Setup("cannot locate user state"))?.join("backline"))
    }

    /// Open a trusted private state directory outside every game and prefix.
    /// Use [Self::open_user] for guarded discovery and deployment of supported games.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let base = files::state(path.as_ref())?;
        let cache = files::state(&base.join("objects"))?;
        if cache != base.join("objects") {
            return Err(Error::Record);
        }
        Ok(Self { base, user_store: Self::user_path().ok(), development: None })
    }

    #[cfg(test)]
    pub(crate) fn isolated(home: &Path) -> Result<Self> {
        let mut store = Self::open(home.join("backline"))?;
        store.user_store = Some(store.base.clone());
        Ok(store)
    }

    pub(crate) fn check_store(&self, game: Game) -> Result<()> {
        if !game.is_example() && !self.user_store.as_ref().is_some_and(|path| {
            path.is_absolute() && path.canonicalize().as_ref().ok() == Some(&self.base)
        }) {
            return Err(Error::SharedStoreRequired);
        }
        Ok(())
    }

    pub(crate) fn receipts(&self, mut visit: impl FnMut(Receipt)) -> Result<()> {
        self.records(|_, record| {
            record.require_settled()?;
            visit(record.current);
            Ok(())
        })
    }

    pub(crate) fn records(&self, mut visit: impl FnMut(&str, Record) -> Result<()>) -> Result<()> {
        for entry in std::fs::read_dir(&self.base)? {
            let name = entry?.file_name();
            let Some(name) = name.to_str() else { continue };
            let Some(key) = name.strip_suffix(".json").filter(|s| files::valid_digest(s)) else { continue };
            let record = Record::load(self, key)?.ok_or(Error::Record)?;
            visit(key, record)?;
        }
        Ok(())
    }

    pub(crate) fn objects(&self) -> PathBuf {
        self.base.join("objects")
    }

    /// Look up a registered target without inspecting its installation.
    pub fn target(&self, id: &str) -> Result<Installation> {
        let (key, epoch) = split_id(id).ok_or(Error::Setup("invalid target ID"))?;
        let mut record = Record::load(self, key)?.ok_or(Error::Setup("unknown target"))?;
        record.select(epoch)?;
        Ok(Installation { store: self.clone(), id: id.into(), game: record.target.game })
    }

    /// Export a fresh verified bundle for a caller who owns placement and removal.
    pub fn export(&self, game: Game, version: &str) -> Result<PathBuf> {
        let _lock = self.lock()?;
        self.idle(game)?;
        let release = self.source(game).release(version, false)?;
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

    pub(crate) fn key(&self) -> &str {
        &self.id[..files::SHA256_HEX_LEN]
    }

    fn name(&self) -> String {
        format!("{}.json", self.key())
    }

    fn read(&self) -> Result<Option<Record>> {
        let mut record = Record::load(&self.store, self.key())?;
        if let Some(record) = &mut record {
            record.select(&self.id[files::SHA256_HEX_LEN..])?;
            if self.game != record.target.game {
                return Err(Error::Stale);
            }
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
        if !restoring {
            return self.verified_target(record);
        }
        let (dir, identity) = record.target.destination()?;
        if identity != record.identity {
            return Err(Error::Stale);
        }
        Ok(Opened { dir, identity, view: record.view.clone() })
    }

    pub(crate) fn verified_target(&self, record: &Record) -> Result<Opened> {
        let opened = record.target.open(&self.store.base)?;
        if opened.identity != record.identity || opened.view != record.view {
            return Err(Error::Stale);
        }
        Ok(opened)
    }

    /// Read cached metadata with a shared process snapshot. Never grants permission to mutate.
    pub fn status(&self, snapshot: &Snapshot) -> Result<Status> {
        self.status_from(self.record()?, snapshot)
    }

    pub(crate) fn status_from(&self, record: Record, snapshot: &Snapshot) -> Result<Status> {
        let (activity, hold_revision) = self.store.activity(record.target.game, snapshot)?;
        Ok(Status {
            id: self.id.clone(),
            bindings: record.bindings(&self.id),
            layout: record.current.selected(record.target.game),
            last_revision: record.last_revision,
            placement: record.target.placement,
            runtime: record.current.runtime,
            release: record.current.version, development: record.current.development,
            generation: record.current.generation,
            recovery_required: record.pending.is_some(),
            retired_revision: record.quarantine.map(|q| q.revision),
            activity, hold_revision,
            requirements: record.target.game.requirements(),
            view: record.view,
        })
    }

    /// Attach another existing Proton prefix to the same deployment.
    pub fn attach(&self, target: Target) -> Result<Self> {
        let (_locks, mut record) = self.access(crate::access::Mode::Registry)?;
        record.require_settled()?;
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
        let id = format!("{}{}", self.key(), epoch);
        record.others.push(Binding { epoch, target, view: opened.view });
        self.save(&record)?;
        Ok(Self { store: self.store.clone(), id, game: self.game })
    }

    /// Detach one profile. The last binding requires a clean installation.
    pub fn unregister(&self) -> Result<()> {
        let (_locks, mut record) = self.access(crate::access::Mode::Registry)?;
        record.require_settled()?;
        if record.target.supports_replacement_review() {
            self.opened(&record, true)?;
        } else {
            self.store.idle(record.target.game)?;
        }
        if let Some(next) = record.others.pop() {
            record.epoch = next.epoch;
            record.target = next.target;
            record.view = next.view;
            return self.save(&record);
        }
        if !record.current.slots.is_empty() || record.current.installed() {
            return Err(Error::Blocked);
        }
        self.erase()
    }

    pub(crate) fn erase(&self) -> Result<()> {
        std::fs::remove_file(self.store.base.join(self.name()))?;
        files::sync_path(&self.store.base)
    }
}

impl Status {
    /// Active game-local selection. A registration alone has no origin.
    pub fn origin(&self) -> Option<crate::RuntimeOrigin> {
        self.layout?;
        crate::RuntimeOrigin::from_parts(&self.release, &self.development)
    }
}
