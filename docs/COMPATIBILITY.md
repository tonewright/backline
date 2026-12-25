# Switching to Backline

**Status:** partly built, 2026-12-25. Compared with Overtone `178969508` and Prelude `2df64c7`. Live game tests are pending.

**Keep one installer in charge of each game directory.** Start with a disposable copy.
See [validation results](VALIDATION.md) for what the tests already cover.

## Before switching

- Compare `status` and `inspect` against the existing installation. Test older releases, patched
  compilers, nested chains, companion files and add-ons. Use the original installer to remove
  unsupported layouts. Follow [migration](PLACEMENT.md#migrate-an-existing-copy) for exact matches.
- If an older registration lacks library or starter identity, preserve its state directory.
  Remove the deployment with the owning version, then register again.
- Use one store in every process. Protect file reads, including background jobs, with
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
Retire the old writer. To roll back, restore the files through the active owner first.

For `permission_refused`, preserve the user's journal and keep the existing installer.
**Never elevate the RPC executable.** The current helper cannot establish a Backline receipt.
Any future privileged helper needs separate review, user consent, independent destination and
publisher checks, verification of original files, activity checks, a journal and verifiable results.
An exit code alone cannot establish success.
