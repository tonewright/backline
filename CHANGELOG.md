# Changelog

## 0.1.0 · Unreleased

### Deployment

- Use `Game::uses_overtone_custody()` to choose the registration and plan
  lock order. Document the [direct ZZZ switch](docs/INTEGRATION.md#zzz-writer-exclusion)
  to a single deployment writer. Refuse to recreate missing borrowed dependencies
  as owned files during repair and updates. Removal leaves those paths untouched.

- Use `plan.local` for ready explicit ZZZ Standalone installs, updates,
  repairs and removals. Legacy receipts, approval revisions, journal formats
  and the additional checks on explicit WuWa layouts stay unchanged.

- Use the trusted game catalog for CLI capabilities, launch policy, layout
  selection and deployment destinations. Rust callers can enumerate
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
  Keep legacy receipts, explicit migrations and the separate Stagehand choice
  of Standalone for fresh game-local installs.

- Review an external start with `preflight_external`, `prepare_external_trial`
  and `begin_external_trial`. The registered game determines eligibility. Only
  Windows WuWa Standalone with a verified Proxy rollback can start a trial.
- Direct GameLocal Windows and UMU commands now enforce each supported game's
  tokenized graphics and texture requirements at dispatch, including ZZZ's
  explicit `-force-d3d12` request.

- Coordinate WuWa registration, deployment and starts with Overtone handoff v1.
  WuWa writers require the shared per-user store. Omitting the layout retains Proxy.
- Quarantine an obsolete WuWa registration by revision and review its replacement separately.
- Inspect an interrupted deployment and recover only the approved target and revision.
- Select a persistent game-local WuWa layout. Preview and migrate a complete Proxy deployment
  to Standalone, then roll back to the saved Proxy version. Legacy WuWa receipts retain Proxy.
- Verify both staged layouts before migration and read back installed files before committing.
  Explicit selections use record format 2. Existing format 1 registrations remain readable.

- Discover physical registrations and verify typed targets under read leases.
- Bind an external runtime to an existing runner or a specific Prelude command.
  Existing activation calls remain available. Direct Windows and UMU launches must match
  the declared game arguments. Raw Windows command tails cannot authorize activation.

- Verify signed releases, list missing artifacts and reuse verified imports. Cancel between files.
- Preview, install, repair and remove game-local files. Preserve original compilers, reject
  conflicting files and recover interrupted writes.
- Preserve original compilers and manage add-ons recorded by earlier releases.
- Manage external runtime versions, including rollback, disable and cleanup across installations.
  Export verified bundles or delegate placement to another provider.
- Review profile paths, build IDs and tagged console edits. Share one receipt across Proton prefixes.

### Launchers

- Review, reserve and observe manual Play for a current signed Windows WuWa
  Standalone binding without a saved rollback. Migration trials still require
  verified Proxy rollback. The two routes have separate single-use tokens.

- Select discovery sources with `Game::discovery_hints()`. Match candidate
  folder names without allocating a lowercase string per entry. Check
  `Target::supports_replacement_review()` and `Target::supports_external_trial()`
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
