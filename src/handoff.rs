// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use prelude_launch::{Activity as Observed, BoundLaunch, Handoff, Launch, Session};
use serde::{Deserialize, Serialize};

use crate::external::ExternalPlay;
use crate::{Deployment, Error, Game, Installation, Intent, LaunchProfile, PresentationIdentity, Report,
            Result, Snapshot, files, presentation::Request};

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
    /// Pass to the matching begin method or [Installation::cancel].
    pub token: String,
    /// Committed receipt information.
    pub report: Report,
    /// Verified runtime inputs for external activation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activation: Option<crate::Activation>,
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
    Sent {
        target: String,
        session: String,
        seen: bool,
        // Existing and external holds have no local handle authority. Keep their exact wire form.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        selection: Option<String>,
    },
}

enum Source<'a> {
    External(&'a str),
    Local(&'a mut Session),
}

fn selection_id(target: &prelude_launch::LaunchTarget, tag: Option<&str>) -> Result<String> {
    let paths = (target.install().root(), target.prefix().map(|p| p.root()));
    match tag {
        Some(tag) => files::fingerprint(&(paths, tag)),
        None => files::fingerprint(&paths),
    }
}

fn name(game: Game) -> &'static str {
    game.spec().hold
}

fn access_state(activity: Observed) -> Activity {
    match activity {
        Observed::Idle => Activity::Idle,
        Observed::Running => Activity::Running,
        _ => Activity::Unknown,
    }
}

fn live(game: Game, snapshot: &Snapshot) -> Result<Activity> {
    Ok(access_state(snapshot.activity(game.observer()?)))
}

impl Deployment {
    /// Clear what is held for a start of each game that is not running now, whoever dispatched it. Only for a host
    /// that knows no start of its own is outstanding, as one that runs alone and has just begun.
    pub fn clear_abandoned(&self) -> Result<()> {
        let _registry = self.lock()?;
        let now = Snapshot::capture();
        for &game in Game::ALL {
            if self.hold(game)?.is_some() && live(game, &now)? == Activity::Idle {
                self.clear(game)?;
            }
        }
        Ok(())
    }

    fn hold(&self, game: Game) -> Result<Option<Hold>> {
        files::record(&self.base, name(game))
    }

    pub(crate) fn activity(&self, game: Game, snapshot: &Snapshot) -> Result<(Activity, Option<String>)> {
        let hold = self.hold(game)?;
        let revision = hold.as_ref().map(files::fingerprint).transpose()?;
        let activity = live(game, snapshot)?;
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
        self.check_idle(game, &Snapshot::capture())
    }

    pub(crate) fn check_idle(&self, game: Game, snapshot: &Snapshot) -> Result<()> {
        match self.activity(game, snapshot)?.0 {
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
        let (_lock, mut record) = self.access(crate::access::Mode::Launch)?;
        if record.target.placement != crate::Placement::GameLocal {
            return Err(Error::Blocked);
        }
        let intent = Intent::Ensure { release: release.into() };
        let report = self.commit(&mut record, intent, revision, true, |_| true)?;
        self.reserve(&record, report, Request::default())
    }

    /// Prepare a managed installation only if the release and all files are already current.
    pub fn prepare_current(&self, release: &str) -> Result<Reservation> {
        self.current(release, Request::default())
    }

    /// Reserve the exact current development build for a checked direct Prelude launch.
    pub fn prepare_development(&self, build: &crate::DevelopmentId) -> Result<Reservation> {
        self.current_development(build, Request::default())
    }

    /// Reserve one reviewed development manual Play. Consume with [Self::begin_external_play].
    pub fn prepare_development_play(&self, review: &crate::DevelopmentPlayReview) -> Result<Reservation> {
        let request = Request { play: Some(ExternalPlay::Development(review)), ..Request::default() };
        self.current_development(&review.build, request)
    }

    fn current_development(&self, build: &crate::DevelopmentId, request: Request<'_>) -> Result<Reservation> {
        let (_lock, record) = self.access(crate::access::Mode::Launch)?;
        if record.current.development.as_ref() != Some(build) {
            return Err(Error::Stale);
        }
        let report = Report { generation: record.current.generation, changed: Vec::new() };
        self.reserve(&record, report, request)
    }

    /// Reserve the current game-local deployment for a runner with explicit effective arguments.
    /// No command is started. Recompute the presentation before [Self::begin_runner].
    pub fn prepare_runner(
        &self, release: &str, profile: &LaunchProfile, identity: &PresentationIdentity,
    ) -> Result<Reservation> {
        self.current(release, Request::runner(profile, identity))
    }

    /// Check fresh arguments, tools, presentation and deployment before a single continuation.
    /// Save the session before continuing. Never retry a lost reply.
    pub fn begin_runner(
        &self, token: &str, profile: &LaunchProfile, identity: &PresentationIdentity,
    ) -> Result<Dispatch> {
        self.authorize(token, Request::runner(profile, identity), None)
    }

    /// Reserve only the reviewed current binding.
    /// Only [Self::begin_external_play] can consume this token.
    pub fn prepare_external_play(&self, review: &crate::ExternalPlayReview) -> Result<Reservation> {
        let request = Request { play: Some(ExternalPlay::Reserve(review)), ..Request::default() };
        self.current(&review.release, request)
    }

    /// Recheck current deployment and fresh route options before one manual Play.
    /// Save the session and start observing before inviting the operator to press Play.
    pub fn begin_external_play(&self, token: &str, current_options: &[String]) -> Result<Dispatch> {
        let request = Request { play: Some(ExternalPlay::Dispatch(current_options)), ..Request::default() };
        self.authorize(token, request, None)
    }

    /// Reserve an already selected managed runtime for a launcher implementing activation v1.
    pub fn prepare_activation(&self, release: &str, profile: &LaunchProfile) -> Result<Reservation> {
        self.current(release, Request { profile: Some(profile), ..Request::default() })
    }

    /// Reserve a continuation for an existing runner. Only [Self::begin_bound_activation] can consume it.
    pub fn prepare_bound_activation(
        &self, release: &str, profile: &LaunchProfile, identity: &PresentationIdentity,
    ) -> Result<Reservation> {
        self.current(release, Request::external(profile, identity))
    }

    /// Reserve one specific Prelude command and its reviewed runner presentation.
    pub fn prepare_bound_activation_launch(
        &self, release: &str, profile: &LaunchProfile, identity: &PresentationIdentity, launch: &Launch,
    ) -> Result<Reservation> {
        self.current(release, Request::external(profile, identity).with_launch(launch))
    }

    fn current(&self, release: &str, request: Request<'_>) -> Result<Reservation> {
        let (_lock, record) = self.access(crate::access::Mode::Launch)?;
        if record.current.runtime.as_ref().is_some_and(|r| !r.enabled)
            || request.profile.is_some() != (record.target.placement == crate::Placement::ManagedExternal) {
            return Err(Error::Blocked);
        }
        if record.current.version.as_deref() != Some(release) {
            return Err(Error::Stale);
        }
        let report = Report { generation: record.current.generation, changed: Vec::new() };
        self.reserve(&record, report, request)
    }

    fn reserve(
        &self, record: &crate::store::Record, report: Report, request: Request<'_>,
    ) -> Result<Reservation> {
        record.require_settled()?;
        let opened = self.opened(record, false)?;
        let (revision, activation) = request.authorization(self, record, &opened)?;
        if request.play.is_some() {
            self.store.idle(record.target.game)?;
        }
        let token = files::token()?;
        let hold = Hold::Prepared {
            token: token.clone(), target: self.id.clone(), revision,
        };
        files::save(&self.store.base, name(record.target.game), &hold)?;
        Ok(Reservation { token, report, activation })
    }

    /// Consume the reservation. A duplicate request cannot authorize another start.
    pub fn begin_dispatch(&self, token: &str) -> Result<Dispatch> {
        self.authorize(token, Request::default(), None)
    }

    /// Revalidate the exact activation profile and consume its single-use reservation.
    pub fn begin_activation(&self, token: &str, profile: &LaunchProfile) -> Result<Dispatch> {
        self.authorize(token, Request { profile: Some(profile), ..Request::default() }, None)
    }

    /// Recheck the presentation and permit the calling runner to continue once. Nothing is spawned.
    pub fn begin_bound_activation(
        &self, token: &str, profile: &LaunchProfile, identity: &PresentationIdentity,
    ) -> Result<Dispatch> {
        self.authorize(token, Request::external(profile, identity), None)
    }

    /// Consume the reservation only for the same presentation and prepared command.
    pub fn begin_bound_activation_launch(
        &self, token: &str, profile: &LaunchProfile, identity: &PresentationIdentity, launch: Launch,
    ) -> Result<BoundLaunch> {
        self.authorize_launch(token, Request::external(profile, identity), launch)
    }

    /// Check a Prelude route against this reservation and bind one attempt. The caller starts it.
    /// Direct Windows and UMU commands must carry the registered game's required argument tokens.
    pub fn begin_launch(&self, token: &str, launch: Launch) -> Result<BoundLaunch> {
        self.authorize_launch(token, Request::default(), launch)
    }

    /// Bind an activation-aware Prelude adapter to the same checked route and profile.
    pub fn begin_activation_launch(
        &self, token: &str, profile: &LaunchProfile, launch: Launch,
    ) -> Result<BoundLaunch> {
        self.authorize_launch(token, Request { profile: Some(profile), ..Request::default() }, launch)
    }

    fn authorize_launch(&self, token: &str, request: Request<'_>, launch: Launch) -> Result<BoundLaunch> {
        let tag = files::token()?;
        let dispatch = self.authorize(token, request.with_launch(&launch), Some(&tag))?;
        Ok(launch.bind_tagged(dispatch.session, tag))
    }

    fn authorize(&self, token: &str, request: Request<'_>, tag: Option<&str>) -> Result<Dispatch> {
        let (_lock, record) = self.access(crate::access::Mode::Launch)?;
        let game = record.target.game;
        let Some(Hold::Prepared { target, token: expected, revision }) = self.store.hold(game)? else {
            return Err(Error::Stale);
        };
        if target != self.id || expected != token || record.pending.is_some() {
            return Err(Error::Stale);
        }
        if request.profile.is_some() != (record.target.placement == crate::Placement::ManagedExternal) {
            return Err(Error::Blocked);
        }
        if record.current.development.is_some() && request.play.is_none() && request.launch.is_none() {
            return Err(Error::Blocked);
        }
        let active = live(game, &Snapshot::capture())?;
        if active != Activity::Idle {
            return Err(Error::Held(active));
        }
        let opened = record.target.open(&self.store.base)?;
        if record.identity != opened.identity || record.view != opened.view {
            return Err(Error::Stale);
        }
        let (current, _) = request.authorization(self, &record, &opened)?;
        if current != revision {
            return Err(Error::Stale);
        }
        let selection = request.launch.map(|launch| selection_id(launch.target(), tag)).transpose()?;
        let active = live(game, &Snapshot::capture())?;
        if active != Activity::Idle {
            return Err(Error::Held(active));
        }
        let session = files::token()?;
        let hold = Hold::Sent { target, session: session.clone(), seen: false, selection };
        files::save(&self.store.base, name(game), &hold)?;
        Ok(Dispatch { session })
    }

    /// Invalidate a reservation that has never been consumed.
    pub fn cancel(&self, token: &str) -> Result<()> {
        let (_lock, record) = self.access(crate::access::Mode::Observe)?;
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
        let (_lock, record) = self.access(crate::access::Mode::Observe)?;
        let game = record.target.game;
        let hold = self.store.hold(game)?.ok_or(Error::Stale)?;
        let owner = match &hold {
            Hold::Prepared { target, .. } | Hold::Sent { target, .. } => target,
        };
        if owner != self.id() || files::fingerprint(&hold)? != revision {
            return Err(Error::Stale);
        }
        match live(game, &Snapshot::capture())? {
            Activity::Idle => self.store.clear(game),
            held => Err(Error::Held(held)),
        }
    }

    /// Reconcile a handoff with independent client evidence. Wrapper exit alone never clears a hold.
    pub fn observe(&self, session: &str) -> Result<Activity> {
        self.observe_with_snapshot(session).map(|(activity, _)| activity)
    }

    /// Follow an external dispatch or resume a lost session. Reuse this snapshot for status.
    pub fn observe_with_snapshot(&self, session: &str) -> Result<(Activity, Snapshot)> {
        let (activity, snapshot) = self.poll(Source::External(session), Snapshot::capture)?;
        Ok((access_state(activity), snapshot))
    }

    /// Poll the session from [Self::begin_launch] once. Reuse the returned snapshot for status.
    pub fn observe_session(&self, session: &mut Session) -> Result<(Observed, Snapshot)> {
        self.poll(Source::Local(session), Snapshot::capture)
    }

    #[cfg(all(test, windows))]
    pub(crate) fn observe_fixture(&self, session: &str, snapshot: Snapshot) -> Result<Activity> {
        self.poll(Source::External(session), || snapshot).map(|(state, _)| access_state(state))
    }

    fn poll(&self, source: Source<'_>, capture: impl FnOnce() -> Snapshot) -> Result<(Observed, Snapshot)> {
        let (_lock, record) = self.access(crate::access::Mode::Observe)?;
        let game = record.target.game;
        let Some(Hold::Sent { target, session: expected, seen, selection }) = self.store.hold(game)? else {
            return Err(Error::Stale);
        };
        let id = match &source {
            Source::External(id) => *id,
            Source::Local(session) => session.binding().ok_or(Error::Stale)?,
        };
        if id != expected || target != self.id {
            return Err(Error::Stale);
        }
        let observer = game.observer()?;
        if let Source::Local(client) = &source
            && (client.game() != observer
                || selection.as_deref() != Some(&selection_id(client.target(), client.binding_tag())?)) {
            return Err(Error::Stale);
        }
        let mut handoff = Handoff::resume(seen);
        let snapshot = capture();
        let activity = match source {
            Source::Local(client) => handoff.observe_session(client, &snapshot),
            Source::External(_) => handoff.observe(observer, &snapshot),
        };
        if activity == Observed::Idle {
            self.store.clear(game)?;
        } else if handoff.seen_client() != seen {
            let hold = Hold::Sent { target, session: expected, seen: handoff.seen_client(), selection };
            files::save(&self.store.base, name(game), &hold)?;
        }
        Ok((activity, snapshot))
    }
}

#[test]
fn older_sent_holds_preserve_evidence_and_revision() {
    let saved = r#"{"state":"sent","target":"target","session":"dispatch","seen":true}"#;
    let hold: Hold = serde_json::from_str(saved).unwrap();
    assert!(matches!(hold, Hold::Sent { seen: true, selection: None, .. }));
    assert_eq!(serde_json::to_string(&hold).unwrap(), saved);
}
