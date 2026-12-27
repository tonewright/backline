// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use cap_fs_ext::{DirExt, MetadataExt};
use cap_std::fs::Dir;
use prelude_launch::Prefix;
use serde::{Deserialize, Serialize};

use crate::{Error, Result, RuntimeLayout, files, release::Slot};

/// Validated installation layouts. The example uses inert text files.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Game {
    /// Wuthering Waves with a separate wrapper and client.
    Wuwa,
    /// Zenless Zone Zero with a single D3D12 runtime.
    Zzz,
    /// Disposable layout used by the quickstart and conformance tests.
    Example,
}

// Only compiled descriptions can grant a destination or a deployment capability.
// The original layout order is part of the v1 receipt contract.
pub(crate) struct Description {
    images: [&'static str; 2],
    directory: &'static str,
    pub hold: &'static str,
    pub section: Option<&'static str>,
    pub console: Option<[&'static str; 3]>,
    pub custody: bool,
    pub addons: &'static [Slot],
    pub local: LocalRuntime,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LocalRuntime {
    ReversibleProxy,
    StandaloneOnly,
    Example,
}

impl LocalRuntime {
    pub fn layouts(self) -> &'static [RuntimeLayout] {
        use RuntimeLayout::*;
        match self {
            Self::ReversibleProxy => &[Proxy, Standalone],
            Self::StandaloneOnly => &[Standalone],
            Self::Example => &[],
        }
    }

    pub fn slots(self) -> &'static [Slot] {
        use Slot::*;
        match self {
            Self::ReversibleProxy | Self::StandaloneOnly => &[Compiler, Schema, D3d12, Dxgi, Startup],
            Self::Example => &[Example],
        }
    }

    pub fn reversible(self) -> bool {
        self == Self::ReversibleProxy
    }
}

impl Game {
    pub(crate) const SUPPORTED: [Self; 2] = [Self::Wuwa, Self::Zzz];

    pub(crate) fn spec(self) -> &'static Description {
        match self {
            Self::Wuwa => &Description {
                images: ["Wuthering Waves.exe", "Client-Win64-Shipping.exe"],
                directory: "Client/Binaries/Win64",
                hold: "wuwa-start.json",
                section: Some("Game.wuwa"),
                console: Some(["Client", "Config", "UserEngine.ini"]),
                custody: true,
                addons: &crate::addons::EXTRA,
                local: LocalRuntime::ReversibleProxy,
            },
            Self::Zzz => &Description {
                images: ["ZenlessZoneZero.exe"; 2],
                directory: "",
                hold: "zzz-start.json",
                section: Some("Game.zzz"),
                console: None,
                custody: false,
                addons: &[],
                local: LocalRuntime::StandaloneOnly,
            },
            Self::Example => &Description {
                images: ["Backline-Example.exe"; 2],
                directory: "",
                hold: "example-start.json",
                section: None,
                console: None,
                custody: false,
                addons: &[],
                local: LocalRuntime::Example,
            },
        }
    }

    pub(crate) fn example(self) -> bool {
        self.spec().local == LocalRuntime::Example
    }

    pub(crate) fn images(self) -> [&'static str; 2] {
        self.spec().images
    }

    pub(crate) fn directory(self) -> &'static str {
        self.spec().directory
    }

    pub(crate) fn observer(self) -> Result<&'static prelude_launch::Game> {
        static WUWA: OnceLock<prelude_launch::Game> = OnceLock::new();
        static ZZZ: OnceLock<prelude_launch::Game> = OnceLock::new();
        static EXAMPLE: OnceLock<prelude_launch::Game> = OnceLock::new();
        let entry = match self {
            Self::Wuwa => &WUWA,
            Self::Zzz => &ZZZ,
            Self::Example => &EXAMPLE,
        };
        if let Some(game) = entry.get() {
            return Ok(game);
        }
        let game = self.description()?;
        Ok(entry.get_or_init(|| game))
    }

    /// Build a Prelude description without touching the installation.
    pub fn description(self) -> Result<prelude_launch::Game> {
        let [starter, client] = self.images();
        let path = if self.directory().is_empty() {
            client.to_owned()
        } else {
            format!("{}/{client}", self.directory())
        };
        Ok(prelude_launch::Game::new(starter, &path)?)
    }
}

/// Caller obligations. Backline cannot inspect options held by another launcher.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub struct Requirements {
    /// Accepted graphics options in preference order. Supply one when nonempty.
    pub graphics: &'static [&'static str],
    /// Graphics options that prevent activation.
    pub incompatible: &'static [&'static str],
    /// Select exactly one installed and current texture tier when nonempty.
    pub tiers: &'static [&'static str],
}

/// Where a Windows runtime observes its paths.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Environment {
    /// Native Windows known folders.
    Windows,
    /// Existing Wine prefix and an explicit account.
    Proton {
        /// Absolute host path of the existing prefix.
        prefix: PathBuf,
        /// Name of the existing guest user.
        guest_user: String,
    },
}

/// Requested destination policy. Unverified strategies fail closed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    /// Manage selected slots in the client's directory.
    #[default]
    GameLocal,
    /// Keep a private, versioned runtime for an activation-aware launcher.
    ManagedExternal,
    /// Forbid all game writes. Reserved until a runtime proves compatibility.
    PrefixOnly,
}

/// A caller-selected installation. Paths refer to existing host directories.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Target {
    /// Selects the installation paths and launch requirements.
    pub game: Game,
    /// Folder containing the starter.
    pub root: PathBuf,
    /// Guest path selection.
    pub environment: Environment,
    /// Existing mod library, never written by Backline.
    pub library: PathBuf,
    /// No implicit fallback between strategies.
    #[serde(default)]
    pub placement: Placement,
}

/// The effective path mapping an integration should verify against its profile.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct View {
    /// Runtime-visible install root for the profile's Install field.
    #[serde(default)]
    pub root: String,
    /// Runtime-visible default executable.
    #[serde(default)]
    pub starter: String,
    /// Absolute runtime-visible client path.
    pub client: String,
    /// Absolute runtime-visible library path.
    pub library: String,
    /// Canonical host directory behind the runtime's library path.
    #[serde(default)]
    pub library_host: PathBuf,
    /// Physical identity detects replacement at the same path.
    #[serde(default)]
    pub library_identity: [u64; 2],
    /// Host path to roaming guest data, when using Proton.
    pub roaming: Option<PathBuf>,
    /// Host path to local guest data, when using Proton.
    pub local: Option<PathBuf>,
    /// Device and directory identity of the selected prefix.
    pub prefix_identity: Option<[u64; 2]>,
}

pub(crate) struct Opened {
    pub dir: Dir,
    pub identity: [u64; 2],
    pub view: View,
}

fn overlaps(a: &Path, b: &Path) -> bool {
    a.starts_with(b) || b.starts_with(a)
}

impl Target {
    pub(crate) fn destination(&self) -> Result<(Dir, [u64; 2])> {
        self.game.binaries(files::directory(&files::absolute(&self.root)?)?)
    }
}

impl Game {
    pub(crate) fn binaries(self, mut dir: Dir) -> Result<(Dir, [u64; 2])> {
        for part in Path::new(self.directory()).components() {
            let name = part.as_os_str();
            dir = match dir.open_dir_nofollow(name) {
                Err(e) if matches!(e.kind(), std::io::ErrorKind::NotADirectory | std::io::ErrorKind::NotFound) => {
                    // Unix can report ENOTDIR for a refused symlink. A missing layout is
                    // skippable in discovery, a link to another installation is not.
                    match dir.symlink_metadata(name) {
                        Ok(info) if info.is_file() => return Err(e.into()),
                        Err(missing) if missing.kind() == std::io::ErrorKind::NotFound => return Err(e.into()),
                        Err(other) => return Err(other.into()),
                        Ok(_) => return Err(Error::UnsafePath(name.to_string_lossy().into_owned())),
                    }
                }
                other => other?,
            };
        }
        let id = dir.dir_metadata()?;
        Ok((dir, [id.dev(), id.ino()]))
    }
}

impl Target {
    pub(crate) fn open(&self, store: &Path) -> Result<Opened> {
        if self.placement == Placement::PrefixOnly {
            return Err(Error::LayoutUnverified);
        }
        let root = files::absolute(&self.root)?;
        let library = files::absolute(&self.library)?;
        if overlaps(&root, store) || overlaps(&root, &library) || overlaps(&library, store) {
            return Err(Error::Setup("choose distinct game, library and state directories"));
        }
        let [starter, client] = self.game.images();
        let parent = files::directory(&root)?;
        files::required(&parent, starter)?;
        let (dir, identity) = self.game.binaries(parent)?;
        if starter != client || !self.game.directory().is_empty() {
            files::required(&dir, client)?;
        }
        let info = files::directory(&library)?.dir_metadata()?;
        let library_identity = [info.dev(), info.ino()];
        let starter = root.join(starter);
        let client = root.join(self.game.directory()).join(client);
        let view = match &self.environment {
            Environment::Windows => {
                if !cfg!(windows) && !self.game.example() {
                    return Err(Error::Setup("select a Proton prefix on Linux"));
                }
                View {
                    root: visible(&root)?,
                    starter: visible(&starter)?,
                    client: visible(&client)?,
                    library: visible(&library)?,
                    library_host: library,
                    library_identity,
                    roaming: None,
                    local: None,
                    prefix_identity: None,
                }
            }
            Environment::Proton { prefix, guest_user } => {
                let prefix = Prefix::open(files::absolute(prefix)?)?;
                if overlaps(prefix.root(), store) {
                    return Err(Error::Setup("store must be outside the prefix"));
                }
                let identity = files::directory(prefix.root())?.dir_metadata()?;
                let guest = |path: &Path| mapped(&prefix, path);
                if self.placement == Placement::ManagedExternal {
                    guest(store)?;
                }
                View {
                    root: guest(&root)?,
                    starter: guest(&starter)?,
                    client: guest(&client)?,
                    library: guest(&library)?,
                    library_host: library,
                    library_identity,
                    roaming: Some(prefix.roaming(guest_user)?),
                    local: Some(prefix.local(guest_user)?),
                    prefix_identity: Some([identity.dev(), identity.ino()]),
                }
            }
        };
        Ok(Opened { dir, identity, view })
    }
}

impl Environment {
    pub(crate) fn runtime_path(&self, path: &Path) -> Result<String> {
        match self {
            Self::Windows => visible(path),
            Self::Proton { prefix, .. } => mapped(&Prefix::open(files::absolute(prefix)?)?, path),
        }
    }
}

fn mapped(prefix: &Prefix, path: &Path) -> Result<String> {
    let guest = prefix.guest(path)?;
    if prefix.host(&guest)? != path {
        return Err(Error::Setup("guest drive does not round trip"));
    }
    Ok(guest.to_string())
}

fn visible(path: &Path) -> Result<String> {
    let path = path.to_str().ok_or(Error::Setup("path is not Unicode"))?;
    if path.starts_with(r"\\?\UNC\") {
        return Err(Error::Setup("network shares are unsupported"));
    }
    Ok(path.strip_prefix(r"\\?\").unwrap_or(path).to_owned())
}
