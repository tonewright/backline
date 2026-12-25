// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use crate::{Deployment, Error, Game, Installation, Intent, Report, Result, Snapshot, files};

/// Observable access state for one game across all matching installations.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Activity {
    /// No matching image, observation fault or pending start.
    Idle,
    /// Prepared, but dispatch has not been authorized.
    Prepared,
    /// At least one game image is visible.
    Running,
    /// Incomplete observation or an unresolved launch handoff.
    Unknown,
}

/// Single-use permission to request dispatch. Keep the token private.
#[derive(Serialize)]
pub struct Reservation {
    /// Required for [Installation::begin_dispatch] or [Installation::cancel].
    pub token: String,
    /// Committed receipt information.
    pub report: Report,
}

/// The caller may now start exactly once and use [Installation::observe] to follow it.
#[derive(Serialize)]
pub struct Dispatch {
    /// Session reference for later observations.
    pub session: String,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
enum Hold {
    Prepared { target: String, token: String, revision: String },
    Sent { target: String, session: String, seen: bool },
}

fn name(game: Game) -> &'static str {
    match game {
        Game::Wuwa => "wuwa-start.json",
        Game::Zzz => "zzz-start.json",
        Game::Example => "example-start.json",
    }
}

fn live(game: Game, snapshot: &Snapshot) -> Activity {
    match snapshot.activity_for_names(&game.images()) {
        prelude_launch::Activity::Idle => Activity::Idle,
        prelude_launch::Activity::Running => Activity::Running,
        _ => Activity::Unknown,
    }
}

impl Deployment {
    fn hold(&self, game: Game) -> Result<Option<Hold>> {
        files::record(&self.base, name(game))
    }

    pub(crate) fn activity(&self, game: Game, snapshot: &Snapshot) -> Result<(Activity, Option<String>)> {
        let hold = self.hold(game)?;
        let revision = hold.as_ref().map(files::fingerprint).transpose()?;
        let activity = live(game, snapshot);
        if activity != Activity::Idle {
            return Ok((activity, revision));
        }
        let status = match hold {
            None => Activity::Idle,
            Some(Hold::Prepared { .. }) => Activity::Prepared,
            Some(Hold::Sent { .. }) => Activity::Unknown,
        };
        Ok((status, revision))
    }

    pub(crate) fn idle(&self, game: Game) -> Result<()> {
        match self.activity(game, &Snapshot::capture())?.0 {
            Activity::Idle => Ok(()),
            held => Err(Error::Held(held)),
        }
    }

    fn clear(&self, game: Game) -> Result<()> {
        std::fs::remove_file(self.base.join(name(game)))?;
        files::sync_path(&self.base)
    }
}

impl Installation {
    /// Commit an approved ensure and publish the start reservation under the same lock.
    pub fn prepare_start(&self, release: &str, revision: &str) -> Result<Reservation> {
        let (_lock, mut record) = self.access(true, true)?;
        let intent = Intent::Ensure { release: release.into() };
        let report = self.commit(&mut record, intent, revision, true, |_| true)?;
        self.reserve(&record, report)
    }

    /// Prepare a managed installation only if the release and all files are already current.
    pub fn prepare_current(&self, release: &str) -> Result<Reservation> {
        let (_lock, record) = self.access(true, true)?;
        if record.current.version.as_deref() != Some(release) {
            return Err(Error::Stale);
        }
        let report = Report { generation: record.current.generation, changed: Vec::new() };
        self.reserve(&record, report)
    }

    fn reserve(&self, record: &crate::store::Record, report: Report) -> Result<Reservation> {
        if record.pending.is_some() {
            return Err(Error::RecoveryRequired);
        }
        let opened = self.opened(record, false)?;
        crate::profile::check(record)?;
        let plan = self.inspect_opened(record, Intent::Repair, &opened, true)?;
        if !plan.ready() || plan.changed() {
            return Err(Error::Stale);
        }
        let token = files::token()?;
        let hold = Hold::Prepared {
            token: token.clone(), target: self.id.clone(), revision: plan.revision,
        };
        files::save(&self.store.base, name(record.target.game), &hold)?;
        Ok(Reservation { token, report })
    }

    /// Consume the reservation. A duplicate request cannot authorize another start.
    pub fn begin_dispatch(&self, token: &str) -> Result<Dispatch> {
        let (_lock, record) = self.access(true, true)?;
        let game = record.target.game;
        let Some(Hold::Prepared { target, token: expected, revision }) = self.store.hold(game)? else {
            return Err(Error::Stale);
        };
        if target != self.id || expected != token || record.pending.is_some() {
            return Err(Error::Stale);
        }
        let active = live(game, &Snapshot::capture());
        if active != Activity::Idle {
            return Err(Error::Held(active));
        }
        let opened = record.target.open(&self.store.base)?;
        if record.identity != opened.identity || record.view != opened.view {
            return Err(Error::Stale);
        }
        crate::profile::check(&record)?;
        let plan = self.inspect_opened(&record, Intent::Repair, &opened, true)?;
        if !plan.ready() || plan.changed() || plan.revision != revision {
            return Err(Error::Stale);
        }
        let active = live(game, &Snapshot::capture());
        if active != Activity::Idle {
            return Err(Error::Held(active));
        }
        let session = files::token()?;
        let hold = Hold::Sent { target, session: session.clone(), seen: false };
        files::save(&self.store.base, name(game), &hold)?;
        Ok(Dispatch { session })
    }

    /// Invalidate a reservation that has never been consumed.
    pub fn cancel(&self, token: &str) -> Result<()> {
        let (_lock, record) = self.access(true, true)?;
        let game = record.target.game;
        match self.store.hold(game)? {
            Some(Hold::Prepared { target, token: expected, .. }) if target == self.id && token == expected => {
                self.store.clear(game)
            }
            _ => Err(Error::Stale),
        }
    }

    /// Release a specific abandoned handoff after the operator has stopped the outstanding launcher.
    /// Never call this based on a timeout or dispatcher exit alone.
    pub fn reconcile_cancelled(&self, revision: &str) -> Result<()> {
        let (_lock, record) = self.access(true, true)?;
        let game = record.target.game;
        let hold = self.store.hold(game)?.ok_or(Error::Stale)?;
        let owner = match &hold {
            Hold::Prepared { target, .. } | Hold::Sent { target, .. } => target,
        };
        if owner != self.id() || files::fingerprint(&hold)? != revision {
            return Err(Error::Stale);
        }
        match live(game, &Snapshot::capture()) {
            Activity::Idle => self.store.clear(game),
            held => Err(Error::Held(held)),
        }
    }

    /// Reconcile a handoff with independent client evidence. Wrapper exit alone never clears a hold.
    pub fn observe(&self, session: &str) -> Result<Activity> {
        self.observe_with_snapshot(session).map(|(activity, _)| activity)
    }

    /// Reuse this poll's evidence for Prelude and status displays on the same refresh.
    pub fn observe_with_snapshot(&self, session: &str) -> Result<(Activity, Snapshot)> {
        let (_lock, record) = self.access(true, true)?;
        let game = record.target.game;
        let Some(Hold::Sent { target, session: expected, seen }) = self.store.hold(game)? else {
            return Err(Error::Stale);
        };
        if session != expected || target != self.id {
            return Err(Error::Stale);
        }
        let snapshot = Snapshot::capture();
        let activity = live(game, &snapshot);
        if seen && activity == Activity::Idle {
            self.store.clear(game)?;
            return Ok((Activity::Idle, snapshot));
        }
        if !seen && snapshot.activity_for_names(&[game.images()[1]]) == prelude_launch::Activity::Running {
            let hold = Hold::Sent { target, session: expected, seen: true };
            files::save(&self.store.base, name(game), &hold)?;
        }
        let activity = if activity == Activity::Idle { Activity::Unknown } else { activity };
        Ok((activity, snapshot))
    }
}
