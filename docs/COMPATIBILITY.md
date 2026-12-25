# Can Backline replace the current deployer?

**Status:** partly built, 2026-12-25. Review against Overtone `178969508`, the standalone deployment design and Prelude `e4a4b0a`.

Use Backline for read-only comparison and isolated integration testing. Keep the existing deployment owner
for live installations until the gates below pass. Never run two writers against the same target.

## What must happen before cutover

| Priority | Current product behavior | Backline and the remaining work |
| --- | --- | --- |
| 1. Guard all readers | Overtone holds reads while the game runs. Timbre drains active readers before Play. | Backline coordinates its own processes through one store. Integrate the same pending, running and unknown states with all product readers, add-on controls, removal and uninstall. A separate CLI cannot enforce this on its own. |
| 2. Preserve existing installs | The current installer recognizes earlier modules, moves eligible ReShade files with their companions, gives OptiScaler an independent slot and restores a displaced compiler. | Backline refuses ambiguous ownership, occupied proxy slots, loose ReShade files and existing chains. Add an explicit migration preview for verified old releases, disabled add-ons, companion collisions and compiler changes during game updates. Verify rollback and removal against legacy fixtures. |
| 3. Complete the profile | The products write runtime-visible settings, maintain tagged game INI entries, select the graphics API and installed texture tier, and record the game build when possible. | Backline verifies the path mapping and reports argument requirements. It never writes the runtime settings, game INI or build record. Reuse a preserving settings editor and keep a single writer per field. Have the product validate the effective route, arguments and tier before changes. |
| 4. Prove release and recovery compatibility | The product selects compatible releases, honors update preferences and can also use developer builds. | Public keys, detached signature encoding, index shape, overlapping contract checks, runtime module names, schema and compiler pin match the reviewed publisher source. Test a real signed release from acquisition through removal. Keep developer builds isolated. Exercise abrupt process loss and filesystem failures on real local volumes. |
| 5. Preserve privileged boundaries | Only the released GUI can request a narrowly scoped elevated install after a permission refusal. | Backline cannot elevate. Keep protected targets on the existing path until the helper can independently verify, journal and report managed placement. Older helper exit codes alone cannot certify this. |
| 6. Validate Proton | Users already deploy game-local files manually under Proton. | Automated tests cover synthetic prefixes and stand-in clients. Verify actual runtimes, settings, shader dependencies and logs under Steam and UMU. Prefix-only needs separate proof of zero game writes. Never fall back silently. |

## Where the design still differs

- **Plans and staging.** `resolve` lists artifacts. `stage` imports caller-supplied files. A ready change
  needs verified staged objects. There is no combined acquisition preview, resumable transfer, progress
  callback or cancellation during an in-flight write. Runtime terms and transport remain caller obligations.
- **Bindings and concurrency.** One registration owns a physical binaries directory. All mutations in the
  store use one nonblocking lock. A second prefix cannot independently bind the same installation, and
  unrelated installs can report `busy`. Joint changes across bindings and per-target locks are future work.
- **External ownership.** Export creates a caller-owned verified copy. No managed external activation,
  persistent external-owner registry, automatic cache eviction or export pin lifecycle is implemented.
- **Wire protocol.** The current `v:1` envelope nests an operation under `request` and takes a registration
  ID. Use the [actual protocol](PROTOCOL.md) and [working example](../examples/external.py). The earlier
  design sketches used a different envelope. A request ID correlates replies only. Persistent operation
  lookup, schema publication and exact retry semantics remain open. Never retry an uncertain start.
- **Scope.** Prelude handles discovery and dispatch. Product cleanup, update preferences, user consent,
  diagnostics, shader children, mod libraries, IPC and the UI stay outside Backline. The products still
  need adapters for these operations. No specific third-party launcher is required.

## Safe sequence

1. Compare `status` and `inspect` with the current installer on idle, disposable copies. Reconcile every
   differing conclusion about ownership. Keep the old implementation as the only writer during comparison.
2. Integrate the shared guard and profile checks. Test conflicts, changed approvals, interrupted writes,
   missed clients and explicit handoff recovery across independent processes.
3. Switch install, repair, Play preparation and removal together for one verified writable target. Disable
   legacy writes for that target. Roll back by recovering and removing with its owning implementation first.
4. Qualify privileged placement, real Linux environments and alternate layouts independently.

Early Backline registrations from before library identity and starter validation can still be inspected,
recovered and removed. An empty newly added path field or changed identity requires removing the old
managed placement and registering the verified selection again. Keep the original state until then.
