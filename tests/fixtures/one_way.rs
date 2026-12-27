// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inert, signed catalogs and real Backline transactions in private temporary directories.

use std::{collections::BTreeMap, fs, path::PathBuf};

use ring::signature::Ed25519KeyPair;

use crate::RuntimeLayout::{Proxy, Standalone};
use crate::{Activity, Deployment, Environment, Error, Game, Installation, Intent, Placement, RuntimeLayout,
            Snapshot, Target, files};

pub(crate) const COMPILER: &[u8] = b"inert compiler";
const STUB: &str = "overtone-d3d12.dll";
const RUNTIME: &str = "overtone-d3d12-runtime.dll";
const SCHEMA: &str = "overtone.settings.json";
const DXGI: &str = "overtone-dxgi.dll";
const START: &str = "overtone-start.dll";
const MIGRATE: Intent = Intent::MigrateLayout { layout: Standalone };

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

    fn stage(&self, layout: RuntimeLayout, version: &str) {
        let dir = self.temp.path();
        let source = self.install.store.source(self.game, Some(layout)).unwrap();
        let release = source.resolve(version, dir).unwrap();
        assert_eq!(release.layout(), Some(layout));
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

    fn fresh(&self, layout: RuntimeLayout) {
        self.stage(layout, "1");
        self.commit(Intent::Install { layout, release: "1".into() });
        self.check(layout, "1");
    }

    fn check(&self, layout: RuntimeLayout, version: &str) {
        let status = self.status();
        assert_eq!(status.layout, Some(layout));
        assert_eq!(status.release.as_deref(), Some(version));
        assert_eq!(status.requirements, self.game.requirements());
        let inventory = self.install.inspect().unwrap();
        assert_eq!(inventory.layout, Some(layout));
        assert!(inventory.slots.iter().all(|slot| !slot.drifted));
        let proxy = layout == Proxy;
        for (dest, name) in [("dxgi.dll", DXGI), ("version.dll", START),
                             ("d3d12.dll", if proxy { STUB } else { RUNTIME }), (SCHEMA, SCHEMA)] {
            if !proxy && matches!(name, DXGI | START) {
                assert!(!self.bin.join(dest).exists());
            } else {
                assert_eq!(fs::read(self.bin.join(dest)).unwrap(), package(name, version).as_bytes());
            }
        }
        assert_eq!(fs::read(self.bin.join("dxcompiler.dll")).unwrap(), COMPILER);
        let plan = self.install.plan(Intent::Repair).unwrap();
        assert!(plan.ready() && !plan.changed());
        assert_eq!(plan.layout, Some(layout));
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

fn proxy() -> Fixture {
    let f = Fixture::new(Game::Wuwa);
    f.fresh(Proxy);
    f.stage(Standalone, "1");
    f
}

#[test]
fn round_trip_restores_every_byte_and_reconciles_a_lost_response() {
    let f = Fixture::new(Game::Wuwa);
    let initial = f.inventory();
    f.fresh(Proxy);
    let before = f.inventory();
    f.stage(Standalone, "1");
    let plan = f.install.plan(MIGRATE).unwrap();
    assert_eq!(plan.layout, Some(Standalone));
    assert_eq!(plan.apply(&f.install).unwrap().changed, ["version.dll", "dxgi.dll", "d3d12.dll"]);
    let reopened = Deployment::isolated(f.temp.path()).unwrap().target(f.install.id()).unwrap();
    assert!(plan.apply(&reopened).is_err());
    let status = reopened.status(&Snapshot::from_names(["idle"])).unwrap();
    assert_eq!(status.last_revision, Some(plan.revision));
    assert_eq!(status.rollback_release.as_deref(), Some("1"));
    f.check(Standalone, "1");
    assert!(f.install.store.eviction(Game::Wuwa, "1").unwrap().objects.is_empty());
    let report = f.commit(Intent::RollbackLayout);
    assert_eq!(report.changed, ["d3d12.dll", "dxgi.dll", "version.dll"]);
    assert_eq!(before, f.inventory());
    f.check(Proxy, "1");
    assert!(f.status().rollback_release.is_none());
    f.commit(Intent::Remove);
    assert_eq!(initial, f.inventory());
    assert_eq!(f.status().layout, None);
}

#[test]
fn fresh_standalone_preserves_borrowed_support_files() {
    let f = Fixture::new(Game::Wuwa);
    fs::write(f.bin.join("dxcompiler.dll"), COMPILER).unwrap();
    fs::write(f.bin.join(SCHEMA), package(SCHEMA, "1")).unwrap();
    let before = f.inventory();
    f.fresh(Standalone);
    f.blocked(Intent::RollbackLayout);
    f.blocked(Intent::Install { layout: Proxy, release: "1".into() });
    f.commit(Intent::Remove);
    assert_eq!(before, f.inventory());
    f.fresh(Proxy);
    f.stage(Standalone, "1");
    f.commit(MIGRATE);
    f.commit(Intent::RollbackLayout);
    f.commit(Intent::Remove);
    assert_eq!(before, f.inventory());
}

#[test]
fn upgrades_repair_and_rollback_keep_the_choice_and_originals() {
    for rollback in [false, true] {
        let f = proxy();
        let before = f.inventory();
        f.commit(MIGRATE);
        f.stage(Standalone, "2");
        f.commit(Intent::Ensure { release: "2".into() });
        f.check(Standalone, "2");
        fs::remove_file(f.bin.join("d3d12.dll")).unwrap();
        f.commit(Intent::Repair);
        f.check(Standalone, "2");
        if rollback {
            let plan = f.install.plan(Intent::RollbackLayout).unwrap();
            let preview = plan.local.as_ref().unwrap();
            assert_eq!(preview.before.release.as_deref(), Some("2"));
            assert_eq!(preview.after.release.as_deref(), Some("1"));
            assert_eq!(preview.before.files.len(), 3);
            assert_eq!(preview.after.files.len(), 5);
            for (name, hash) in &preview.after.files {
                assert_eq!(*hash, files::hash(&before[*name]));
            }
            plan.apply(&f.install).unwrap();
            assert_eq!(f.inventory(), before);
            f.check(Proxy, "1");
        }
        f.commit(Intent::Remove);
        assert_eq!(fs::read(f.bin.join("dxcompiler.dll")).unwrap(), b"original");
        assert!(!f.bin.join("d3d12.dll").exists());
    }
}

#[test]
fn default_proxy_receipts_and_zzz_keep_their_legacy_layouts() {
    for (game, layout) in [(Game::Wuwa, Proxy), (Game::Zzz, Standalone)] {
        let f = Fixture::new(game);
        let before = f.inventory();
        f.stage(layout, "1");
        f.commit(Intent::Ensure { release: "1".into() });
        f.check(layout, "1");
        let mut record = f.install.record().unwrap();
        assert_eq!(record.format, 1);
        assert!(record.current.layout.is_none());
        record.format = 99;
        f.install.save(&record).unwrap();
        assert!(matches!(f.install.record(), Err(Error::Record)));
        record.format = 1;
        f.install.save(&record).unwrap();
        if game == Game::Wuwa {
            f.stage(Standalone, "1");
            f.commit(MIGRATE);
            assert_eq!(f.install.record().unwrap().format, 2);
            f.check(Standalone, "1");
        } else {
            assert!(f.install.store.source(game, Some(Proxy)).is_err());
            f.blocked(MIGRATE);
        }
        f.commit(Intent::Remove);
        assert_eq!(f.inventory(), before);
    }
}

#[test]
fn transition_requires_both_verified_images_and_original_before_changes() {
    let f = proxy();
    for intent in [MIGRATE, Intent::RollbackLayout] {
        let plan = f.install.plan(intent).unwrap();
        let before = f.inventory();
        for bytes in [package(STUB, "1"), package(RUNTIME, "1"), package(SCHEMA, "1"), package(START, "1"),
                      package(DXGI, "1"), "inert compiler".into(), "original".into()] {
            let path = f.cached(bytes.as_bytes());
            fs::remove_file(&path).unwrap();
            assert!(plan.apply(&f.install).is_err());
            fs::write(&path, "corruption").unwrap();
            assert!(plan.apply(&f.install).is_err());
            assert_eq!(f.inventory(), before);
            assert!(!f.status().recovery_required);
            fs::write(path, bytes).unwrap();
        }
        plan.apply(&f.install).unwrap();
    }
}

#[test]
fn signed_catalog_changes_revoke_approval_and_never_redirect_the_runtime() {
    let f = proxy();
    let before = f.inventory();
    let plan = f.install.plan(MIGRATE).unwrap();
    let source = f.install.store.source(Game::Wuwa, Some(Standalone)).unwrap();
    let dir = f.temp.path();
    f.publish(&catalog(2));
    source.resolve("1", dir).unwrap();
    assert!(matches!(plan.apply(&f.install), Err(Error::Stale)));
    for (i, (from, to)) in [
        (RUNTIME, "missing.dll"), ("settings = 3", "settings = 4"),
        ("windows-x86_64", "linux-x86_64"), ("contracts =", "withdrawn = true\ncontracts ="),
        (SCHEMA, "different.json"),
        (&files::hash(package(RUNTIME, "1").as_bytes()), files::hash(package(STUB, "1").as_bytes()).as_str()),
    ].into_iter().enumerate() {
        f.publish(&catalog(i as u64 + 3).replace(from, to));
        assert!(source.resolve("1", dir).is_err());
        f.blocked(MIGRATE);
        assert!(plan.apply(&f.install).is_err());
        assert_eq!(f.inventory(), before);
    }
    f.publish(&catalog(1));
    assert!(source.resolve("1", dir).is_err());
    f.commit(Intent::Remove);
}

#[test]
fn invalid_downloads_and_untrusted_catalogs_never_stage() {
    let f = Fixture::new(Game::Wuwa);
    let source = f.install.store.source(Game::Wuwa, Some(Standalone)).unwrap();
    let dir = f.temp.path();
    fs::write(dir.join("index.toml.sig"), "00").unwrap();
    assert!(source.resolve("1", dir).is_err());
    f.publish(&catalog(1).replace("2099", "2000"));
    assert!(source.resolve("1", dir).is_err());
    f.publish(&catalog(1));
    source.resolve("1", dir).unwrap();
    fs::write(dir.join("dxcompiler.dll"), COMPILER).unwrap();
    fs::write(dir.join(SCHEMA), package(SCHEMA, "1")).unwrap();
    assert!(source.stage("1", dir).is_err());
    fs::write(dir.join(RUNTIME), "damaged").unwrap();
    assert!(source.stage("1", dir).is_err());
    let missing = source.missing("1").unwrap();
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].name, RUNTIME);
    f.blocked(Intent::Install { layout: Standalone, release: "1".into() });
}

#[test]
fn foreign_modules_and_graphics_tools_are_never_moved_or_adopted() {
    let f = Fixture::new(Game::Wuwa);
    f.stage(Standalone, "1");
    f.stage(Proxy, "1");
    for name in ["dxgi.dll", "version.dll", "d3d12.dll", "dxgi.reshade.dll", "d3d12.reshade.dll",
                 "winmm.dll", "winhttp.dll", "DBGHELP.DLL", "wininet.dll", "d3d11.dll"] {
        fs::write(f.bin.join(name), "foreign").unwrap();
        let before = f.inventory();
        for layout in [Proxy, Standalone] {
            f.blocked(Intent::Install { layout, release: "1".into() });
        }
        assert_eq!(before, f.inventory());
        fs::remove_file(f.bin.join(name)).unwrap();
    }
    fs::write(f.bin.join("d3d12.dll"), package(RUNTIME, "1")).unwrap();
    f.blocked(Intent::Install { layout: Standalone, release: "1".into() });
    fs::remove_file(f.bin.join("d3d12.dll")).unwrap();
    f.fresh(Proxy);
    let chain = f.bin.join("overtone-chain");
    fs::create_dir(&chain).unwrap();
    fs::write(chain.join("ReShade.dll"), "tool").unwrap();
    f.blocked(MIGRATE);
    assert_eq!(fs::read(chain.join("ReShade.dll")).unwrap(), b"tool");
    fs::remove_file(chain.join("ReShade.dll")).unwrap();
    fs::remove_dir(chain).unwrap();
    f.commit(MIGRATE);
    fs::write(f.bin.join("OptiScaler.ini"), "preferences").unwrap();
    fs::write(f.bin.join("version.dll"), "OptiScaler").unwrap();
    assert!(f.install.inspect().unwrap().conflicts.contains(&"version.dll"));
    for action in [Intent::RollbackLayout, Intent::Remove, Intent::Repair] {
        f.blocked(action);
    }
    assert_eq!(fs::read(f.bin.join("OptiScaler.ini")).unwrap(), b"preferences");
    assert_eq!(fs::read(f.bin.join("version.dll")).unwrap(), b"OptiScaler");
}

#[test]
fn approvals_bind_the_directory_files_receipt_and_idle_state() {
    let f = proxy();
    let plan = f.install.plan(MIGRATE).unwrap();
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
    fs::write(path, &before["dxgi.dll"]).unwrap();
    let mut record = f.install.record().unwrap();
    record.current.generation += 1;
    f.install.save(&record).unwrap();
    assert!(matches!(plan.apply(&f.install), Err(Error::Stale)));
    assert_eq!(before, f.inventory());
}

#[cfg(unix)]
#[test]
fn attached_prefix_changes_approval_and_only_last_user_removes() {
    let f = proxy();
    let plan = f.install.plan(MIGRATE).unwrap();
    let mut target = f.install.record().unwrap().target;
    target.environment = prefix(f.temp.path(), "other");
    let other = f.install.attach(target).unwrap();
    assert!(matches!(plan.apply(&f.install), Err(Error::Stale)));
    f.commit(MIGRATE);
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
fn legacy_proxy_without_startup_stays_removable() {
    let f = Fixture::new(Game::Wuwa);
    let initial = f.inventory();
    f.stage(Proxy, "1");
    f.publish(&catalog(2).replace(START, "no-start.dll"));
    f.install.store.resolve(f.game, "1", f.temp.path()).unwrap();
    f.commit(Intent::Ensure { release: "1".into() });
    assert_eq!(f.install.inspect().unwrap().layout, Some(Proxy));
    assert!(!f.bin.join("version.dll").exists());
    assert!(matches!(f.install.plan(MIGRATE), Err(Error::Setup(_))));
    f.commit(Intent::Remove);
    assert_eq!(initial, f.inventory());
}

#[test]
fn explicit_eviction_respects_current_and_saved_layouts() {
    let f = proxy();
    f.commit(MIGRATE);
    let source = f.install.store.source(f.game, Some(Standalone)).unwrap();
    assert!(source.eviction("1").unwrap().objects.is_empty());
    assert!(f.install.store.eviction(f.game, "1").unwrap().objects.is_empty());
    f.commit(Intent::Remove);
    let eviction = source.eviction("1").unwrap();
    let runtime = f.cached(package(RUNTIME, "1").as_bytes());
    assert!(runtime.exists());
    source.evict("1", &eviction.revision).unwrap();
    assert!(!runtime.exists());
    assert!(f.cached(package(STUB, "1").as_bytes()).exists());
}

#[path = "ownership.rs"]
mod ownership;

#[path = "trial.rs"]
mod trial;
