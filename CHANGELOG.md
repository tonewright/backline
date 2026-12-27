# Changelog

## 0.1.0 · Unreleased

### Breaking changes

- Both games use [Standalone](docs/ONE-WAY-IN.md) for game-local deployment.
  Backline is the sole writer. Remove Proxy, ownership transfer, delegation,
  migration trials and add-on relocation from callers. Preserve unsupported
  records, journals and original files.
- Select acquisition and eviction through `store.source(game)`. Omit `layout`
  from installation and acquisition requests. The CLI rejects obsolete fields.
  Check the returned layout and refresh outstanding approvals.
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

### Tools and examples

- Use `backline-deploy` from Rust or `backline rpc` for [JSON requests](docs/PROTOCOL.md).
- Exercise deployment and launch tracking with disposable Rust and Python
  clients. Test signed fixtures and interrupted writes separately.
- Package the Linux CLI with corresponding source and notices in CI.
