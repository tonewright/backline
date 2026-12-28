// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ffi::OsStr;

use prelude_launch::{Entry, Launch, Route};
use serde::{Deserialize, Serialize};

use crate::{Activation, Environment, Error, Installation, LaunchProfile, Result, catalog::Opened,
            files, store::Record};

/// Caller fingerprint of the reviewed runner, session, effective options and presentation.
/// Derive it again from current inputs before dispatch. Never include a reservation token.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PresentationIdentity {
    /// Binding protocol version. Currently 1.
    pub v: u32,
    /// Lowercase SHA-256 of the adapter's versioned canonical description.
    pub sha256: String,
}

#[derive(Default)]
pub(crate) struct Request<'a> {
    pub profile: Option<&'a LaunchProfile>,
    pub presentation: Option<&'a PresentationIdentity>,
    pub launch: Option<&'a Launch>,
    pub runner: Option<&'a LaunchProfile>,
    pub play: Option<crate::external::ExternalPlay<'a>>,
}

impl<'a> Request<'a> {
    pub fn external(profile: &'a LaunchProfile, identity: &'a PresentationIdentity) -> Self {
        Self { profile: Some(profile), presentation: Some(identity), ..Self::default() }
    }

    pub fn runner(profile: &'a LaunchProfile, identity: &'a PresentationIdentity) -> Self {
        Self { runner: Some(profile), presentation: Some(identity), ..Self::default() }
    }

    pub fn with_launch(self, launch: &'a Launch) -> Self {
        Self { launch: Some(launch), ..self }
    }

    pub fn authorization(
        &self, install: &Installation, record: &Record, opened: &Opened,
    ) -> Result<(String, Option<Activation>)> {
        if let Some(play) = self.play {
            if self.launch.is_some() || self.profile.is_some() || self.presentation.is_some() {
                return Err(Error::Blocked);
            }
            let revision = install.external_authorization(record, opened, play)?;
            return Ok((revision, None));
        }
        if self.presentation.is_some_and(|id| id.v != 1 || !files::valid_digest(&id.sha256)) {
            return Err(Error::Setup("invalid presentation identity"));
        }
        if let Some(profile) = self.runner {
            // Game-local continuation cannot consume a generic, managed or manual Play hold.
            let identity = self.presentation.ok_or(Error::Blocked)?;
            let (revision, _) = install.activation_revision(record, opened, Some(profile))?;
            return Ok((files::fingerprint(&("local-runner-v1", revision, profile, identity))?, None));
        }
        let command = match self.launch {
            Some(launch) => self.command(record, launch)?,
            None => None,
        };
        let (revision, activation) = install.activation_revision(record, opened, self.profile)?;
        // A runner continuation has no command. It cannot consume a local launch approval.
        let revision = match self.presentation {
            Some(identity) => files::fingerprint(&("presentation", revision, identity, command))?,
            None => revision,
        };
        Ok((revision, activation))
    }

    fn command(&self, record: &Record, launch: &Launch) -> Result<Option<String>> {
        if record.current.development.is_some() && !matches!(launch.route(), Route::Windows | Route::Umu(_)) {
            return Err(Error::Blocked);
        }
        let selected = launch.target();
        let prefix = match &record.target.environment {
            Environment::Windows => None,
            Environment::Proton { prefix, .. } => Some(files::absolute(prefix)?),
        };
        if selected.install().game() != record.target.game.observer()?
            || selected.install().root() != files::absolute(&record.target.root)?
            || selected.prefix().map(|p| p.root()) != prefix.as_deref() {
            return Err(Error::Stale);
        }
        if let Some(profile) = self.profile {
            match launch.game_arguments() {
                Some(args) if args.iter().map(|s| s.as_os_str()).ne(profile.arguments.iter().map(OsStr::new)) => {
                    return Err(Error::Stale);
                }
                None if matches!(launch.route(), Route::Windows) => {
                    return Err(Error::Setup("activation requires tokenized Windows arguments"));
                }
                _ => {}
            }
        } else if matches!(launch.route(), Route::Windows | Route::Umu(_)) {
            crate::route::check_direct(record, launch.game_arguments())?;
        }
        let cmd = launch.prepare().map_err(|_| Error::Setup("invalid Prelude launch route"))?;
        if self.presentation.is_none() {
            return Ok(None);
        }
        let route = match launch.route() {
            Route::Windows => ("windows", None),
            Route::Umu(_) => ("umu", None),
            Route::Launcher { .. } => ("launcher", None),
            Route::Steam { candidate, .. } => {
                ("steam", Some((candidate.library().as_os_str().as_encoded_bytes(), candidate.app_id())))
            }
            _ => return Err(Error::Setup("unsupported bound launch route")),
        };
        let args: Vec<_> = cmd.get_args().map(OsStr::as_encoded_bytes).collect();
        let vars: Vec<_> = cmd.get_envs()
            .map(|(key, value)| (key.as_encoded_bytes(), value.map(OsStr::as_encoded_bytes))).collect();
        files::fingerprint(&(
            route, launch.selected_entry() == Entry::Client, launch.requests_consent(),
            cmd.get_program().as_encoded_bytes(), cmd.get_current_dir().map(|p| p.as_os_str().as_encoded_bytes()),
            args, vars,
        )).map(Some)
    }
}
