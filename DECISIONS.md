# Backline documentation

| Task | Guide |
| --- | --- |
| Follow a deployment from trusted description to recovery | [Architecture](docs/ARCHITECTURE.md) |
| Try a local example | [Quickstart](README.md) |
| Choose discovery sources from the game catalog | [Discovery hints](docs/INTEGRATION.md#select-discovery-sources) |
| Find and guard installations, register and deploy | [Launcher integration](docs/INTEGRATION.md) |
| Reconcile signed catalogs and stage a reviewed release | [Stagehand catalog handoff](docs/CATALOG.md) |
| Bind an external runtime to a runner or Prelude launch | [External activation](docs/ACTIVATION.md) |
| Review WuWa and ZZZ file inventories | [Joint review](docs/CATALOG.md#shared-native-deployment-preview) and [game-local previews](docs/PROTOCOL.md#review-changes) |
| Look up a JSON request or error | [CLI reference](docs/PROTOCOL.md) |
| Restore originals or recover a failed launch | [Placement and recovery](docs/PLACEMENT.md) |
| Deploy Standalone for WuWa and ZZZ | [ONE-WAY-IN](docs/ONE-WAY-IN.md) |
| Review manual Play on a current Standalone binding | [Current binding API](docs/INTEGRATION.md#review-routine-manual-play) |
| Review a replaced directory or interrupted deployment | [Registration and recovery](docs/PLACEMENT.md#review-a-replaced-directory) |
| Switch an existing installer to Backline | [Migration checklist](docs/COMPATIBILITY.md) |
| Check test coverage and performance | [Validation](docs/VALIDATION.md) |
| Protect user data or report a vulnerability | [Security](SECURITY.md) |
| Check dependencies or release history | [Notices](NOTICES.md) and [changelog](CHANGELOG.md) |
| Contribute | [Contributing](CONTRIBUTING.md), [repository guide](CLAUDE.md) and [agent instructions](AGENTS.md) |

Backline owns the deployment record and launch reservation. [Prelude](NOTICES.md) owns
process observation, prefix mapping and launch commands. Use `backline_deploy::prelude`
when passing Rust types between the two libraries. See the [Stagehand handoff](docs/CATALOG.md)
for the tested dependency pair and external observation rules.
