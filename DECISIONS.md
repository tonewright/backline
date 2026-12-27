# Backline documentation

| Task | Guide |
| --- | --- |
| Follow a deployment from trusted description to recovery | [Architecture](docs/ARCHITECTURE.md) |
| Try a local example | [Quickstart](README.md) |
| Choose discovery sources from the game catalog | [Discovery hints](docs/INTEGRATION.md#select-discovery-sources) |
| Find and guard installations, register and deploy | [Launcher integration](docs/INTEGRATION.md) |
| Reconcile signed catalogs and stage a reviewed release | [Stagehand catalog handoff](docs/CATALOG.md) |
| Bind an external runtime to a runner or Prelude launch | [External activation](docs/ACTIVATION.md) |
| Review explicit WuWa and ZZZ file inventories | [Game-local previews](docs/PROTOCOL.md#review-changes) |
| Look up a JSON request or error | [CLI reference](docs/PROTOCOL.md) |
| Migrate files or recover a failed launch | [Placement and recovery](docs/PLACEMENT.md) |
| Choose, migrate or roll back a WuWa layout | [ONE-WAY-IN](docs/ONE-WAY-IN.md) |
| Review manual Play on a current Standalone binding | [Current binding API](docs/INTEGRATION.md#review-routine-manual-play) |
| Review an external trial with game-specific graphics policy | [Trial API](docs/INTEGRATION.md#review-an-external-trial) and [Stagehand handoff](docs/ONE-WAY-IN.md#stagehand-handoff) |
| Switch ZZZ directly to Backline | [Single deployment writer](docs/INTEGRATION.md#zzz-writer-exclusion) |
| Check Overtone custody, recover a claim or quarantine a registration | [Custody](docs/CUSTODY.md) |
| Switch an existing installer to Backline | [Migration checklist](docs/COMPATIBILITY.md) |
| Check test coverage and performance | [Validation](docs/VALIDATION.md) |
| Protect user data or report a vulnerability | [Security](SECURITY.md) |
| Check dependencies or release history | [Notices](NOTICES.md) and [changelog](CHANGELOG.md) |
| Contribute | [Contributing](CONTRIBUTING.md), [repository guide](CLAUDE.md) and [agent instructions](AGENTS.md) |

Backline owns the deployment record and launch reservation. [Prelude](NOTICES.md) owns
process observation, prefix mapping and launch commands. Use `backline_deploy::prelude`
when passing Rust types between the two libraries. See the [Stagehand handoff](docs/CATALOG.md)
for the tested dependency pair and external observation rules.
