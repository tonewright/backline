# Changelog

## 0.1.0 · Unreleased

### Standalone deployment

- **Breaking API change.** Use `store.source(game)` for acquisition and
  eviction. Remove `layout` from Rust and CLI inputs. Review `DeploymentPreview`
  and `FileInventory` and switch manual Play callers to `ExternalPlayReview`.

- Review game-local files and changes in one pass with `Installation::review`.
  Refresh approvals for both games. Updates that change the installed file
  digests require a distinct release version.

- Require the shared user store and replacement review for both games.
  Check retained files before commit and include parked WuWa tools and
  supported v1 ZZZ deployments in reviewed inventories.

- **Breaking change.** Both games select only Standalone. Use the
  [host integration guide](docs/CATALOG.md) to remove custody, legacy
  placement, migration trials, transfer and add-on relocation callers.
  The CLI rejects obsolete requests. Recreate approvals and launch reviews.
- Preserve plain Standalone receipts, original files and borrowed dependencies.
  Unsupported older receipts and transfer-bound journals fail closed.
  Use [current Play](docs/INTEGRATION.md#review-routine-manual-play) for
  reviewed manual starts on eligible Windows WuWa bindings.

### Deployment

- Use the trusted game catalog for CLI capabilities, launch policy
  and deployment destinations. Rust callers can enumerate
  `Game::ALL`, including the inert example. The CLI v1 response is unchanged.
- Refuse ownership entries outside the game's allowed destinations. Check
  every journal destination and both digests before applying or undoing files.
  Preserve the pending journal on malformed input.

- Use Prelude `d9ef142` through Backline’s re-export. Linux thread labels
  still block writes while visible. A label alone cannot confirm a client
  or clear an external hold after exit.

- Read the verified store-wide floor and original signed bytes with
  `Deployment::accepted_catalog`, including after selection refusal or expiry.
  `Source::at_catalog` checks the approved sequence and digest under lock.
  A corrupt prior acceptance blocks replacement. A signed empty catalog
  advances the floor and authorizes no release.
- Centralize trusted client paths, writable slots, layouts and ownership rules.
- Direct GameLocal Windows and UMU commands now enforce each supported game's
  tokenized graphics and texture requirements at dispatch, including ZZZ's
  explicit `-force-d3d12` request.

- Require the shared Backline user store for WuWa.
- Quarantine an obsolete game-local registration by revision and review its replacement separately.
- Inspect an interrupted deployment and recover only the approved target and revision.
- Discover physical registrations and verify typed targets under read leases.
- Bind an external runtime to an existing runner or a specific Prelude command.
  Existing activation calls remain available. Direct Windows and UMU launches must match
  the declared game arguments. Raw Windows command tails cannot authorize activation.

- Verify signed releases, list missing artifacts and reuse verified imports. Cancel between files.
- Preview, install, repair and remove game-local files. Preserve original compilers, reject
  conflicting files and recover interrupted writes.
- Manage external runtime versions, including rollback, disable and cleanup across installations.
  Export verified bundles.
- Review profile paths, build IDs and tagged console edits. Share one receipt across Proton prefixes.

### Launchers

- Review, reserve and observe manual Play for a current signed Windows WuWa
  Standalone binding. Recheck fresh options before consuming the token.
- Select discovery sources with `Game::discovery_hints()`. Match candidate
  folder names without allocating a lowercase string per entry. Check
  `Target::supports_replacement_review()` and `Target::supports_external_play()`
  before offering their respective reviews.

- Coordinate readers and launches through the Rust API and [JSON CLI](docs/PROTOCOL.md).
  Report the last committed revision for lost replies.
- Check arguments, texture tiers, graphics tool conflicts and competing settings writers.
- Bind [activation v1](docs/ACTIVATION.md) to verified files, the selected prefix and launch profile.
- Use Prelude's shared observer, direct Windows client handles and faster Windows process collector
  with Tool Help fallback.

### Examples and packaging

- Fix a Windows handoff test that could relaunch while the previous child was still listed.
- Use `backline-deploy` for the Rust package and `backline rpc` for the CLI.
  The JSON protocol and installation records are unchanged.
- Fetch Prelude from its upstream Git repository and expose it as `backline_deploy::prelude`.
- Exercise deployment and launch tracking with disposable Rust and Python clients.
  Test signed releases and forced interruptions separately.
- Package the Linux CLI with corresponding source and notices in CI.
