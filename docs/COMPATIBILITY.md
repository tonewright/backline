# Switching to Backline

**Keep one installer in charge of each game directory.** Start with a disposable copy.
The [validation results](VALIDATION.md) cover disposable installations. Live game tests are pending.

## Before switching

- Switch every deployment caller to Stagehand and Backline at once. Remove direct
  writes from Play, startup, helpers, CLI, background updates, repair and uninstall.
  Never invoke a legacy writer on a refusal or a lost response.
- Require a clean destination or a supported Standalone receipt. Do not mix builds
  that write to the same location. Stop on competing work or unresolved old state,
  including any outstanding transfer known to the host. Backline no longer reads
  Overtone's private store. See [unsupported state](ONE-WAY-IN.md#unsupported-state).
- Check `status` and `inspect`. Preserve originals, borrowed files, unknown modules
  and active tools. Do not infer ownership from a matching hash.
- If an older registration lacks library or starter identity, preserve its state directory.
  Remove the deployment with the owning version, then register again.
- Use `Deployment::open_user()` in every process. Preserve existing private stores
  on refusal. Rebuild callers for the [Standalone API](CATALOG.md#standalone-api-change)
  and refresh approvals. Protect file reads, including background jobs, with
  [read guards](INTEGRATION.md#start-a-game). Stop readers before Play. Coordinate profile
  writes with the overlay and legacy tools.
- Keep download policy, distribution terms, player consent and version selection in the product.
  Separate developer overrides from signed releases. Verify build IDs and actual runner arguments.

## Test each launch path

| Path | Verify |
| --- | --- |
| Windows | Install, launch, update and remove on a writable copy. Check which runtime loaded. |
| Steam and UMU on native Linux | Check process visibility, guest paths, selected prefix, settings, runtime version, logs and shader compilation. Repeat with a shared installation and another prefix. |
| [Managed external](ACTIVATION.md) | Confirm the game loads the selected bundle and companion files. Check rollback, graphics conflicts and removal. Compare game files after successful and failed starts. |
| Prefix-only | Remains disabled. A real client must leave game files untouched, including temporary files, configuration and failed starts. |

Exercise interrupted writes, stale approvals and abandoned launches across applications.
Test full disks, access denial, game patches, concurrent launches and restricted sandboxes.

## Switch the installer

Switch install, update, repair, removal and Play preparation together on one writable target.
Verify the supported host contains no fallback to direct placement.

For `permission_refused`, preserve the user's journal and stop. Never fall back to another writer.
**Never elevate the RPC executable.** Overtone's current helper cannot create a Backline receipt.
