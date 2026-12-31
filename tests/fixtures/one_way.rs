// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inert, signed catalogs and real Backline transactions in private temporary directories.

use std::{collections::BTreeMap, fs, path::PathBuf};

use ring::signature::Ed25519KeyPair;

use crate::RuntimeLayout::Standalone;
use crate::{Activity, Deployment, Environment, Error, Game, Installation, Intent, Placement,
            Snapshot, Target, files};

pub(crate) const COMPILER: &[u8] = b"inert compiler";
const STUB: &str = "overtone-d3d12.dll";
const RUNTIME: &str = "overtone-d3d12-runtime.dll";
const SCHEMA: &str = "overtone.settings.json";
const DXGI: &str = "overtone-dxgi.dll";
const START: &str = "overtone-start.dll";

pub(crate) fn signer() -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[7; 32]).unwrap()
}

fn package(name: &str, version: &str) -> String {
    format!("inert {name} {version}")
}

fn catalog(sequence: u64) -> String {
    let mut text = format!("format = 1\nsequence = {sequence}\nexpires = \"2099-12-31\"\n");
    for version in ["1", "2"] {
        text += &format!("[[release]]\nproduct = \"runtime\"\nversion = \"{version}\"\ncontracts = {{ settings = 3 }}\n");
        for name in [SCHEMA, STUB, DXGI, START, RUNTIME] {
            let bytes = package(name, version);
            text += &format!(r#"
[[release.file]]
name = "{name}"
url = "https://example.invalid"
size = {}
sha256 = "{}"
machine = "windows-x86_64"
"#, bytes.len(), files::hash(bytes.as_bytes()));
        }
    }
    text
}

struct Fixture {
    temp: tempfile::TempDir,
    game: Game,
    install: Installation,
    bin: PathBuf,
    library: PathBuf,
    #[cfg(target_os = "linux")]
    _fork: std::sync::RwLockReadGuard<'static, ()>,
}

#[cfg(unix)]
pub(crate) fn prefix(base: &std::path::Path, folder: &str) -> Environment {
    use std::os::unix::fs::symlink;
    let prefix = base.join(folder);
    for name in ["Local", "Roaming"] {
        fs::create_dir_all(prefix.join("drive_c/users/user/AppData").join(name)).unwrap();
    }
    fs::create_dir(prefix.join("dosdevices")).unwrap();
    symlink("../drive_c", prefix.join("dosdevices/c:")).unwrap();
    symlink(base, prefix.join("dosdevices/g:")).unwrap();
    Environment::Proton { prefix, guest_user: "user".into() }
}

impl Fixture {
    fn new(game: Game) -> Self {
        let temp = tempfile::tempdir().unwrap();
        let base = temp.path();
        let root = base.join("game");
        let library = base.join("library");
        let bin = root.join(game.directory());
        fs::create_dir_all(&bin).unwrap();
        fs::create_dir(&library).unwrap();
        fs::write(root.join(game.images()[0]), b"starter").unwrap();
        fs::write(bin.join(game.images()[1]), b"client").unwrap();
        fs::write(bin.join("dxcompiler.dll"), b"original").unwrap();
        fs::write(bin.join("archive.pak"), b"archive").unwrap();
        fs::write(bin.join("settings.toml"), b"preferences").unwrap();
        fs::write(library.join("mod.ini"), b"mod").unwrap();
        #[cfg(unix)]
        let environment = prefix(base, "pfx");
        #[cfg(windows)]
        let environment = Environment::Windows;
        #[cfg(target_os = "linux")]
        let _fork = crate::FIXTURE_FORK.read().unwrap();
        let store = Deployment::isolated(base).unwrap();
        let target = Target { game, root, library: library.clone(), environment, placement: Placement::GameLocal };
        let install = store.register(target).unwrap();
        let f = Self {
            temp, game, install, bin, library,
            #[cfg(target_os = "linux")]
            _fork,
        };
        f.publish(&catalog(1));
        f
    }

    fn publish(&self, text: &str) {
        let dir = self.temp.path();
        fs::write(dir.join("index.toml"), text).unwrap();
        let signature = signer().sign(text.as_bytes());
        fs::write(dir.join("index.toml.sig"), hex::encode(signature.as_ref())).unwrap();
    }

    fn stage(&self, version: &str) {
        let dir = self.temp.path();
        let source = self.install.store.source(self.game);
        let release = source.resolve(version, dir).unwrap();
        assert_eq!(release.layout(), Some(Standalone));
        for artifact in source.missing(version).unwrap() {
            let bytes = package(&artifact.name, version);
            let input = if artifact.name == "dxcompiler.dll" { COMPILER } else { bytes.as_bytes() };
            fs::write(dir.join(artifact.name), input).unwrap();
        }
        assert_eq!(source.stage(version, dir).unwrap(), release);
        assert!(source.missing(version).unwrap().is_empty());
    }

    fn commit(&self, intent: Intent) -> crate::Report {
        let plan = self.install.plan(intent).unwrap();
        assert!(plan.ready(), "{plan:?}");
        plan.apply(&self.install).unwrap()
    }

    fn fresh(&self) {
        self.stage("1");
        self.commit(Intent::Install { release: "1".into() });
        self.check("1");
    }

    fn check(&self, version: &str) {
        let status = self.status();
        assert_eq!(status.layout, Some(Standalone));
        assert_eq!(status.release.as_deref(), Some(version));
        assert_eq!(status.requirements, self.game.requirements());
        let inventory = self.install.inspect().unwrap();
        assert_eq!(inventory.layout, Some(Standalone));
        assert!(inventory.slots.iter().all(|slot| !slot.drifted));
        for (dest, name) in [("dxgi.dll", DXGI), ("version.dll", START),
                             ("d3d12.dll", RUNTIME), (SCHEMA, SCHEMA)] {
            if matches!(name, DXGI | START) {
                assert!(!self.bin.join(dest).exists());
            } else {
                assert_eq!(fs::read(self.bin.join(dest)).unwrap(), package(name, version).as_bytes());
            }
        }
        assert_eq!(fs::read(self.bin.join("dxcompiler.dll")).unwrap(), COMPILER);
        let plan = self.install.plan(Intent::Repair).unwrap();
        assert!(plan.ready() && !plan.changed());
        assert_eq!(plan.layout, Some(Standalone));
    }

    fn status(&self) -> crate::Status {
        self.install.status(&Snapshot::from_names(["idle"])).unwrap()
    }

    fn inventory(&self) -> BTreeMap<String, Vec<u8>> {
        assert_eq!(fs::read(self.library.join("mod.ini")).unwrap(), b"mod");
        fs::read_dir(&self.bin).unwrap().map(|item| {
            let entry = item.unwrap();
            (entry.file_name().into_string().unwrap(), fs::read(entry.path()).unwrap())
        }).collect()
    }

    fn cached(&self, data: &[u8]) -> PathBuf {
        self.install.store.objects().join(files::hash(data))
    }

    fn blocked(&self, intent: Intent) {
        if let Ok(plan) = self.install.plan(intent) {
            assert!(!plan.ready(), "{plan:?}");
            assert!(plan.apply(&self.install).is_err());
        }
    }
}

fn installed() -> Fixture {
    let f = Fixture::new(Game::Wuwa);
    f.fresh();
    f
}

#[test]
fn acquisition_and_ensure_install_only_standalone() {
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        let before = f.inventory();
        let store = &f.install.store;
        let release = store.source(game).resolve("1", f.temp.path()).unwrap();
        assert_eq!(release.layout(), Some(Standalone));
        let names: Vec<_> = release.artifacts().iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["dxcompiler.dll", SCHEMA, RUNTIME]);
        f.stage("1");
        f.commit(Intent::Ensure { release: "1".into() });
        f.check("1");
        let remove = f.install.plan(Intent::Remove).unwrap();
        remove.apply(&f.install).unwrap();
        let reopened = Deployment::isolated(f.temp.path()).unwrap().target(f.install.id()).unwrap();
        assert_eq!(reopened.record().unwrap().last_revision, Some(remove.revision));
        assert_eq!(before, f.inventory());
    }
}

#[test]
fn only_a_new_settings_format_blocks_deployment_and_nothing_blocks_the_cache() {
    let moved = |sequence, contracts: &str| {
        let row = "version = \"2\"\ncontracts = ";
        catalog(sequence).replace(&format!("{row}{{ settings = 3 }}"), &format!("{row}{{ {contracts} }}"))
    };
    let f = installed();
    f.publish(&moved(2, "settings = 4, description = 99"));
    f.stage("2");
    assert!(matches!(f.install.plan(Intent::Ensure { release: "2".into() }), Err(Error::Release(_))));
    f.check("1");
    f.publish(&moved(3, "settings = 3, description = 99"));
    f.stage("2");
    f.commit(Intent::Ensure { release: "2".into() });
    f.check("2");
}

#[test]
fn install_and_ensure_preserve_the_registered_policy() {
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        let before = f.inventory();
        f.fresh();
        f.stage("2");
        f.commit(Intent::Ensure { release: "2".into() });
        f.check("2");
        assert_eq!(f.install.record().unwrap().current.layout, Some(Standalone));
        f.commit(Intent::Remove);
        assert_eq!(f.inventory(), before);
    }
}

#[test]
fn a_tool_in_a_place_of_ours_stops_a_deploy_and_no_other_tool_does() {
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        f.stage("1");
        let refused = ["d3d12.dll", "d3d11.dll", "dxgi.dll"];
        for name in &refused[..if game.refuses_dxgi() { 3 } else { 2 }] {
            fs::write(f.bin.join(name), "foreign").unwrap();
            let before = f.inventory();
            f.blocked(Intent::Install { release: "1".into() });
            assert_eq!(before, f.inventory());
            fs::remove_file(f.bin.join(name)).unwrap();
        }
        fs::write(f.bin.join("d3d12.dll"), package(RUNTIME, "1")).unwrap();
        f.blocked(Intent::Install { release: "1".into() });
        fs::remove_file(f.bin.join("d3d12.dll")).unwrap();

        for name in ["version.dll", "dxgi.reshade.dll", "d3d12.reshade.dll", "winmm.dll", "winhttp.dll", "DBGHELP.DLL", "wininet.dll", "OptiScaler.ini"] {
            fs::write(f.bin.join(name), "tool").unwrap();
        }
        fs::create_dir_all(f.bin.join("overtone-chain/reshade")).unwrap();
        fs::write(f.bin.join("overtone-chain/reshade/dxgi.dll"), "tool").unwrap();
        let chain = f.bin.with_file_name("chain");
        let hide = |on: bool| if on { fs::rename(f.bin.join("overtone-chain"), &chain) } else { fs::rename(&chain, f.bin.join("overtone-chain")) }.unwrap();
        hide(true);
        let before = f.inventory();
        hide(false);
        f.commit(Intent::Install { release: "1".into() });
        fs::write(f.bin.join("dxgi.dll"), "a tool put there later").unwrap();
        assert_eq!(f.install.inspect().unwrap().conflicts.contains(&"dxgi.dll"), game.refuses_dxgi());
        assert_eq!(f.install.plan(Intent::Repair).unwrap().ready(), !game.refuses_dxgi());
        f.commit(Intent::Remove);
        assert_eq!(fs::read(f.bin.join("dxgi.dll")).unwrap(), b"a tool put there later");
        fs::remove_file(f.bin.join("dxgi.dll")).unwrap();
        hide(true);
        assert_eq!(before, f.inventory());
    }
}

#[test]
fn approvals_bind_the_directory_files_receipt_and_idle_state() {
    let f = installed();
    let plan = f.install.plan(Intent::Repair).unwrap();
    let before = f.inventory();
    for name in Game::Wuwa.images() {
        let snapshot = Snapshot::from_names([name]);
        assert!(matches!(f.install.store.check_idle(f.game, &snapshot), Err(Error::Held(Activity::Running))));
    }
    let unknown = Snapshot::failed(std::io::Error::other("uncertain"));
    assert!(matches!(f.install.store.check_idle(f.game, &unknown), Err(Error::Held(Activity::Unknown))));
    let hold = f.install.store.base.join("wuwa-start.json");
    fs::write(&hold, r#"{"state":"sent","target":"busy","session":"pending","seen":false}"#).unwrap();
    assert!(matches!(plan.apply(&f.install), Err(Error::Held(Activity::Unknown))));
    fs::remove_file(hold).unwrap();
    let moved = f.bin.with_file_name("original");
    fs::rename(&f.bin, &moved).unwrap();
    fs::create_dir(&f.bin).unwrap();
    for (name, bytes) in &before {
        fs::write(f.bin.join(name), bytes).unwrap();
    }
    assert!(matches!(plan.apply(&f.install), Err(Error::Stale)));
    fs::rename(&f.bin, f.bin.with_file_name("replacement")).unwrap();
    fs::rename(moved, &f.bin).unwrap();
    let path = f.bin.join("dxgi.dll");
    fs::write(&path, b"foreign").unwrap();
    assert!(plan.apply(&f.install).is_err());
    fs::remove_file(path).unwrap();
    let mut record = f.install.record().unwrap();
    record.current.generation += 1;
    f.install.save(&record).unwrap();
    assert!(matches!(plan.apply(&f.install), Err(Error::Stale)));
    assert_eq!(before, f.inventory());
}

#[cfg(unix)]
#[test]
fn attached_prefix_changes_approval_and_only_last_user_removes() {
    let f = installed();
    let plan = f.install.plan(Intent::Repair).unwrap();
    let mut target = f.install.record().unwrap().target;
    target.environment = prefix(f.temp.path(), "other");
    let other = f.install.attach(target.clone()).unwrap();
    let snapshot = Snapshot::from_names(["idle"]);
    let (selected, status) = other.registration_status(&snapshot).unwrap();
    assert_eq!(selected.id, other.id());
    assert_eq!(selected.target, target);
    assert_eq!(selected.view, status.view);
    assert_eq!(selected.bindings.len(), 2);
    assert_eq!(selected.bindings, f.install.registration_status(&snapshot).unwrap().0.bindings);
    let drive = f.temp.path().join("other/dosdevices/g:");
    fs::rename(&drive, drive.with_file_name("h:")).unwrap();
    assert!(other.registration_status(&snapshot).is_err());
    assert!(f.install.registration_status(&snapshot).is_ok());
    fs::rename(drive.with_file_name("h:"), drive).unwrap();
    assert!(matches!(plan.apply(&f.install), Err(Error::Stale)));
    assert_eq!(other.inspect().unwrap().layout, Some(Standalone));
    f.blocked(Intent::Remove);
    other.unregister().unwrap();
    f.commit(Intent::Remove);
    f.install.unregister().unwrap();
}

#[path = "interruption.rs"]
mod interruption;

pub(crate) use interruption::checkpoint;

#[test]
fn eviction_respects_current_runtime() {
    let f = installed();
    let source = f.install.store.source(f.game);
    assert!(source.eviction("1").unwrap().objects.is_empty());
    f.commit(Intent::Remove);
    let eviction = source.eviction("1").unwrap();
    let runtime = f.cached(package(RUNTIME, "1").as_bytes());
    assert!(runtime.exists());
    source.evict("1", &eviction.revision).unwrap();
    assert!(!runtime.exists());
    assert!(!f.cached(package(STUB, "1").as_bytes()).exists());
}

#[path = "accepted_catalog.rs"]
mod accepted_catalog;

#[path = "replacement.rs"]
mod replacement;

#[path = "standalone_preview.rs"]
mod standalone_preview;

#[path = "external.rs"]
mod external;

#[test]
fn registration_reply_loss_recovers_only_the_precommitted_id() {
    for game in [Game::Wuwa, Game::Zzz] {
        let f = Fixture::new(game);
        let target = f.install.read_guard().unwrap().registration().unwrap().target;
        let store = &f.install.store;
        let registered = store.review_registration(&target).unwrap();
        assert!(store.reserve_registration(&target, &registered.revision).is_err());
        f.install.unregister().unwrap();
        let review = store.review_registration(&target).unwrap();
        let id = store.reserve_registration(&target, &review.revision).unwrap();
        assert!(store.target(&id).is_err());
        assert!(store.register_reserved(target.clone(), "other", &id).is_err());
        let mut changed = target.clone();
        changed.library = f.temp.path().join("different");
        fs::create_dir(&changed.library).unwrap();
        let other = store.review_registration(&changed).unwrap();
        assert!(store.register_reserved(changed, &other.revision, &id).is_err());
        let reopen = || Deployment::isolated(f.temp.path()).unwrap();
        drop(reopen().register_reserved(target.clone(), &review.revision, &id).unwrap());
        let binding = reopen().target(&id).unwrap();
        let actual = binding.read_guard().unwrap().registration().unwrap();
        assert_eq!(actual.id, id);
        assert_eq!(actual.target, target);
        assert_eq!(actual.directory_identity, review.directory_identity);
        assert_eq!(actual.bindings, std::slice::from_ref(&id));
        assert!(store.cancel_registration(&id, &review.revision).is_err());
        assert!(store.register_reserved(target.clone(), &review.revision, &id).is_err());
        binding.unregister().unwrap();
        assert!(store.target(&id).is_err());
        assert!(store.register_reserved(target.clone(), &review.revision, &id).is_err());
        assert!(store.reserve_registration(&target, &review.revision).is_err());
    }
}

#[test]
fn registration_reservation_never_adopts_an_unrelated_binding() {
    let f = Fixture::new(Game::Zzz);
    let target = f.install.read_guard().unwrap().registration().unwrap().target;
    let store = &f.install.store;
    f.install.unregister().unwrap();
    let review = || store.review_registration(&target).unwrap().revision;
    let mut revision = review();
    let lost = store.reserve_registration(&target, &revision).unwrap();
    let id = store.reserve_registration(&target, &revision).unwrap();
    assert_ne!(lost, id);
    assert!(store.register_reserved(target.clone(), &revision, &lost).is_err());
    assert!(store.cancel_registration(&lost, &revision).is_err());
    store.cancel_registration(&id, &revision).unwrap();
    assert!(store.register_reserved(target.clone(), &revision, &id).is_err());
    assert_ne!(revision, review());
    revision = review();
    let id = store.reserve_registration(&target, &revision).unwrap();
    let other = store.register_reviewed(target.clone(), &revision).unwrap();
    assert_ne!(other.id(), id);
    assert!(store.target(&id).is_err());
    assert!(store.register_reserved(target.clone(), &revision, &id).is_err());
    assert_eq!(store.register(target.clone()).unwrap().id(), other.id());
    other.unregister().unwrap();
    assert!(store.register_reviewed(target.clone(), &revision).is_err());
    assert!(store.register_reserved(target.clone(), &review(), &id).is_err());
}
