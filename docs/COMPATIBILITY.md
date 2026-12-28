# Switching to Backline

Backline must be the only program changing the deployment files. Start with
a disposable copy. The [fixture results](VALIDATION.md) cover file operations
and simulated launches. Verify the actual runtime in each supported runner
before enabling it for players.

## Upgrade from Backline 0.1.0

Existing signed installations can stay in place. Update callers that match
every `Intent` variant. Only trusted native hosts may use `SelectDevelopment`
or `ReturnToSigned`. Keep both out of manager and CLI requests.

Upgrade every application sharing the store before using development builds.
On game-local installations, check `status.origin()` before deciding that a
runtime is missing. A development receipt has no signed release version.
Use [the recovery guide](HOST-BUILDS.md#reopen-without-development-authority)
if the original checkout is gone.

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
- If an older registration lacks a library identity or starter path, preserve
  its state directory and stop. An unsupported receipt grants no permission
  to remove files or to retry with another installer.
- Use `Deployment::open_user()` in every process. Preserve existing private stores
  on refusal. Rebuild callers for the [Standalone API](CATALOG.md#standalone-api-change)
  and refresh approvals. Protect file reads, including background jobs, with
  [read guards](INTEGRATION.md#find-an-existing-registration). Stop readers before Play. Coordinate profile
  writes with the overlay and legacy tools.
- Keep download policy, distribution terms, player consent and version selection in the product.
  Separate developer overrides from signed releases. Verify build IDs and actual runner arguments.

## Test each launch path

| Path | Verify |
| --- | --- |
| Windows | Install, launch, update and remove on a writable copy. Check which runtime loaded. |
| Steam and UMU on native Linux | Check process visibility, guest paths, selected prefix, settings, runtime version, logs and shader compilation. Repeat with a shared installation and another prefix. |
| [Managed external](ACTIVATION.md) | Confirm the game loads the selected bundle and companion files. Check rollback, graphics conflicts and removal. Compare game files after successful and failed starts. |
| Prefix-only | Reject this placement. Backline does not support it. |

Exercise interrupted writes, stale approvals and abandoned launches across applications.
Test full disks, access denial, game patches, concurrent launches and restricted sandboxes.

## When an operation fails

Preserve the receipt, original files and pending journal. Follow
[deployment recovery](PLACEMENT.md#recover-a-deployment) for interrupted
writes and [launch recovery](PLACEMENT.md#recover-a-launch) for unresolved
starts. On `permission_refused`, stop and check directory access. Never
elevate the launcher or use a helper to bypass a refusal.
