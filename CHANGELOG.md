# Changelog

## Unreleased

- Share registration ID lengths, receipt versions and size limits across
  readers and writers. Existing IDs, approvals and receipts remain valid.
- Read [verified registration status during Play](docs/INTEGRATION.md#read-registration-status-during-play)
  without changing the hold or reading deployed files.
- Reserve an exact reviewed registration ID before committing, then
  [recover a lost reply](docs/PLACEMENT.md#recover-a-registration) by ID.
- Read the active runtime origin on a game-local read guard and compare
  both pending origins with the saved preview during recovery. See how to
  [recover without producer access](docs/HOST-BUILDS.md#reopen-without-development-authority).
- Verify [local development evidence](docs/HOST-BUILDS.md) with one parser
  and a fresh host authority lookup. The `development-fixtures` feature
  includes inert vectors for both games. Trusted native hosts can stage,
  select, repair and authorize Play with live enrollment. Recheck authority
  during apply and roll back on revocation. Match the new `SelectDevelopment`
  and `ReturnToSigned` intents explicitly. Upgrade all hosts before use.
  Development receipts use format 3 and carry a separate build identity.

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
