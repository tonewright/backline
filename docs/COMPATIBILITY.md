# Moving deployment to Backline

**Status:** partly built, 2026-12-25. Compared with Overtone `178969508` and Prelude `2df64c7`. Production cutover still needs product and runtime testing.

The standalone library and CLI can be exercised on disposable installations. Keep the existing installer
as the sole writer on live targets until their owner has completed the checks below. A successful file
test provides no evidence that a game loaded a module.

## What the library covers

| Area | Available here | Remaining work for the integrator |
| --- | --- | --- |
| Reading while idle | `read_guard` holds shared OS locks. A pending launch, incomplete observation or recovery journal prevents a new reader. | Wrap every product reader, including background jobs. Drain the guards before Play. Use one store in every process. |
| Installed copies | Explicit migration recognizes exact signed activation modules, kept originals, changed game compilers and selected WuWa add-ons. | Compare on copies of each supported historical layout. Remove unmatched versions with their original owner or select the matching accepted release first. |
| Profiles | Reviewed path and build edits, tagged WuWa INI changes, argument and tier checks. Starts check runtime paths again. | Supply effective arguments and the product's actual build evidence. Coordinate the settings writer with the overlay and legacy tools. |
| Releases | Signed index, staged hashes, missing files, repair, rollback, export and explicit eviction. | Enforce user consent, distribution terms, download policy and version preferences. Keep developer overrides separate from signed releases. |
| Protected directories | `permission_refused` is distinct. The capability response reports `elevation:false`. | Leave protected installs on the existing path. The current helper cannot establish a Backline receipt. |
| Proton | Multiple existing prefixes can share one physical deployment and original. Each gets its own runtime-visible paths. | Run actual Steam and UMU sessions on native Linux. Verify process visibility, settings, runtime version, logs and shader compilation. |
| Independent launchers | The JSON interface supports single-use dispatch, [external activation](ACTIVATION.md), graphics conflicts, verified exports and explicit placement ownership. | Confirm effective Steam or runner settings. A token authorizes one dispatch only. The caller must track failures and drain its own readers. |

## Boundaries for shipping

1. Compare status and inventory on disposable copies. Resolve every ownership discrepancy before changing
   the writer. Unknown active chain folders, ambiguous tools and companion layouts needing relocation
   require the former owner. A marker string alone never authorizes moving a file.
2. Switch install, update, repair, remove and Play preparation together on one writable target. Exercise
   interrupted writes, stale approvals and abandoned sessions across independent applications. Retire the
   old writer for that target. Roll back through the active owner before enabling its predecessor.
3. For an access denial, preserve the normal user's journal. Only the released product can arrange consent
   for a separately reviewed helper. It must independently re-open a fixed catalog destination, verify
   publisher data and preimages, check activity, journal each change and return verifiable results before
   the user process records success. A zero exit code, caller-supplied path list or unsigned receipt is
   insufficient. Never elevate the RPC executable.
4. For managed external placement, verify that the launcher's adapter actually uses the selected
   bundle, handles its companion files and preserves the game directory on both success and failure.
   Exercise a runtime update, rollback, graphics conflict and removal with each supported runner.
5. Qualify new layouts independently. Prefix-only needs a real client test proving zero game writes,
   including temporary files, configuration, activation and failed starts. Backline refuses it explicitly.
   Existing manual game-local Proton use is useful evidence for that route only.

Earlier registrations without a complete library or starter identity remain inspectable and removable.
Preserve the state directory, remove through the owning version and register the selection again. Read
[validation](VALIDATION.md) for what has actually been exercised.
