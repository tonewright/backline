# Changelog

## Unreleased

- Follow a registered folder that was renamed or whose library moved with
  `rebind`, find its binding with `bound`, and let go of one that is gone
  with `forget_gone`. [See when to use each](docs/PLACEMENT.md#follow-a-folder).
- Clear start reservations no program will answer with `clear_abandoned`.
- Deploy beside tools the runtime loads itself. ReShade in `overtone-chain`
  and OptiScaler under a name of its own no longer block. A foreign
  `d3d12.dll` or `d3d11.dll` still does.
- Deploy WuWa beside another tool's `dxgi.dll`, such as ReShade under the
  name its installer gives it. The Standalone runtime needs no such file.
  ZZZ's client ends itself beside one, so there it still blocks. Ask
  `Game::refuses_dxgi` which of the two a game is.
- Compare only the `settings` contract, the one format Backline reads and
  edits, and only when deploying. Backline 0.2.0 compiled in a number for
  every product contract. It refused to cache or deploy a runtime from any
  release that moved one. Callers choose a set whose products agree.
  [Stagehand does](docs/CATALOG.md#integrate-acquisition). Receipts and
  approvals are unchanged.
- Add `SETTINGS_VERSION`, so a caller can check at build time that this
  Backline reads the settings its own runtime writes.

## 0.2.0 · 2026-12-28

### Upgrading from 0.1.0

- Update exhaustive matches on `Intent` to handle `SelectDevelopment` and
  `ReturnToSigned`. Reject both in public manager and CLI requests.
- Upgrade all applications sharing the store before enabling development
  builds. Their receipts use format 3. Existing signed receipts, registration
  IDs and approvals keep their meaning. The Prelude pin stays at v0.1.0.
- For game-local deployments, read `status.origin()` to distinguish a signed
  release, a development build and an empty registration. A missing
  `release` alone no longer proves the runtime is absent.

### Registration and Play

- Read [verified registration status during Play](docs/INTEGRATION.md#read-registration-status-during-play)
  without changing the hold or reading deployed files.
- Reserve an exact reviewed registration ID before committing, then
  [recover a lost reply](docs/PLACEMENT.md#recover-a-registration) by ID.

### Development builds

- Trusted native hosts can [verify, stage and select a build](docs/HOST-BUILDS.md)
  for either game. Selection, repair and Play require current producer
  enrollment. Backline rechecks authority during apply and rolls back on
  revocation. The `development-fixtures` feature adds inert test data only.
- Compare both pending origins with the saved preview during recovery.
  [Recover, remove or return to an eligible signed release](docs/HOST-BUILDS.md#reopen-without-development-authority)
  even after losing the producer. Development leaves the signed catalog unchanged.

## 0.1.0 · 2026-12-27

### Upgrading from earlier Git revisions

- The Prelude v0.1.0 re-export now names its file and launch types `GameFiles` and
  `LaunchTarget`. Backline's `Target`, `Installation` and saved registrations are unchanged.
  Proton launches require guest mappings for both the starter and client.
- Backline now ships only the Rust library. Move command-line integrations
  to Stagehand. The former `backline rpc` requests and Linux executable
  archive are retired. Review the new workflow before switching callers.
- Both games use [Standalone](docs/ONE-WAY-IN.md) for game-local deployment.
  Backline is the sole writer. Remove Proxy, ownership transfer, delegation,
  migration trials and add-on relocation from callers. Preserve unsupported
  records, journals and original files.
- Select acquisition and eviction through `store.source(game)`. Omit `layout`
  from installation and acquisition requests.
  Check the returned layout and refresh outstanding approvals. Unknown
  fields on unit actions and Windows environment records are now rejected.
- Use `Deployment::open_user()` for guarded discovery and deployment on both
  games. Review [replaced directories](docs/PLACEMENT.md#review-a-replaced-directory)
  separately before registering a replacement.
- Use `DeploymentPreview` and `FileInventory` for reviewed files and
  `ExternalPlayReview` for manual Play. See the [caller guide](docs/CATALOG.md).

### Deployment and recovery

- Bind an existing runner to its effective arguments, tools and presentation
  with `prepare_runner` and `begin_runner`. Keep manual Play separate.
- Verify signed releases, list missing artifacts and reuse verified imports.
  `Deployment::accepted_catalog` exposes the verified sequence, digest,
  exact bytes and signature even after a release refusal. `Source::at_catalog`
  checks the reviewed sequence and digest before importing files.
- Read a game-local inspection and plan together with `Installation::review`.
  Include parked WuWa tools and supported v1 ZZZ receipts in inventories.
  Verify retained files before committing a changed receipt. Changed signed
  file sets require a distinct release version.
- Preserve originals and borrowed dependencies. Refuse unowned runtime
  modules and changed managed files. Validate journal destinations and
  digests before recovery. Match interrupted work to its binding and revision.
- Share a receipt across Proton prefixes. Review profile paths, build IDs
  and tagged console edits separately.
- Manage external runtime versions, disable or remove a selection, collect
  unused copies and export verified bundles.

### Launchers

- Discover candidates with `Game::discovery_hints()` and verify physical
  registrations under read guards. Check each game's graphics and texture
  requirements on direct Windows and UMU launches.
- Review a manual Windows WuWa start on a current signed deployment. Recheck
  fresh options before consuming the reservation. Track delayed client starts.
- Bind [external activation](docs/ACTIVATION.md) to a runner or Prelude
  command. Check the profile, prefix and verified files before dispatch.
- Re-export [Prelude](NOTICES.md). Use direct Windows client handles for
  observation. Linux thread labels block writes while visible but cannot
  confirm a client start by themselves.
