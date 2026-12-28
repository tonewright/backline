# Backline documentation

| Task | Guide |
| --- | --- |
| Find the code responsible for each deployment step | [Architecture](docs/ARCHITECTURE.md) |
| Try a local example | [Quickstart](README.md) |
| Choose discovery sources from the game catalog | [Discovery hints](docs/INTEGRATION.md#select-discovery-sources) |
| Distinguish game files, launch targets and deployment registrations | [Launcher integration](docs/INTEGRATION.md) |
| Reconcile signed catalogs and stage a reviewed release | [Stagehand integration](docs/CATALOG.md) |
| Bind an external runtime to a runner or Prelude launch | [External activation](docs/ACTIVATION.md) |
| Compare files before and after deployment | [Joint review](docs/CATALOG.md#shared-native-deployment-preview) and [game-local previews](docs/INTEGRATION.md#review-changes) |
| Respond to deployment errors | [Error codes](docs/INTEGRATION.md#handle-failures) |
| Read a verified binding during Play | [Registration status](docs/INTEGRATION.md#read-registration-status-during-play) |
| Recover a registration after a lost reply | [Reserved ID](docs/PLACEMENT.md#recover-a-registration) |
| Restore originals or recover a failed launch | [Placement and recovery](docs/PLACEMENT.md) |
| Deploy Standalone for WuWa and ZZZ | [ONE-WAY-IN](docs/ONE-WAY-IN.md) |
| Authorize development placement, repair and Play | [Native host authority](docs/HOST-BUILDS.md#verify-a-development-build) |
| Verify inert producer evidence without a sibling checkout | [Portable exchange](docs/HOST-BUILDS.md#use-the-portable-exchange) |
| Recover a local switch without the checkout | [Plain store recovery](docs/HOST-BUILDS.md#reopen-without-development-authority) |
| Check local build support and resume ZZZ Play | [Host builds](docs/HOST-BUILDS.md) |
| Review manual Play on a current Standalone binding | [Current binding API](docs/INTEGRATION.md#review-routine-manual-play) |
| Review a replaced directory or interrupted deployment | [Registration and recovery](docs/PLACEMENT.md#review-a-replaced-directory) |
| Switch an existing installer to Backline | [Migration checklist](docs/COMPATIBILITY.md) |
| Check test coverage and performance | [Validation](docs/VALIDATION.md) |
| Protect user data or report a vulnerability | [Security](SECURITY.md) |
| Check dependencies or release history | [Notices](NOTICES.md) and [changelog](CHANGELOG.md) |
| Contribute | [Contributing](CONTRIBUTING.md), [repository guide](CLAUDE.md) and [agent instructions](AGENTS.md) |

For a first integration, start with the [launcher guide](docs/INTEGRATION.md).
For an existing deployment, check [compatibility](docs/COMPATIBILITY.md)
before changing files.
