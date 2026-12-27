# Backline architecture

Backline owns the Overtone deployment, its receipts and the hold for one start.
Stagehand chooses compatible products, collects approvals and coordinates
ownership. Prelude handles discovery, prefix mapping and process observation.
The library accepts caller-supplied files and returns a reviewed command or
external session to the host. It never downloads, elevates or starts the game.

## Where decisions belong

| Question | Owner |
| --- | --- |
| Which game, executable, paths, launch rules and layouts are supported? | [Compiled game catalog](../src/catalog.rs) and [fixed destination names](../src/catalog/slots.rs) |
| Does this selection still refer to the same directory and guest paths? | [Target validation](../src/catalog/target.rs), [registration](../src/registration.rs) and [access locks](../src/access.rs) |
| Which bytes may be imported and reused? | [Signed release selection](../src/release.rs), [acquisition](../src/acquisition.rs) and [cache verification](../src/cache.rs) |
| Which owned and borrowed files would change? | [Inventory scan](../src/transaction/scan.rs), [layout rules](../src/layout.rs) and [plan](../src/plan.rs) |
| Which writer may commit or recover? | [Custody](../src/custody.rs), [store](../src/store.rs) and [transaction](../src/transaction.rs) |
| How can the approved installation start? | [Route validation](../src/route.rs), [external trial](../src/trial.rs) and [handoff](../src/handoff.rs) |

## Keep policy in the catalog

The public `Game` selects a compiled description. The CLI serializes `Game::ALL`
and asks each entry for its local layouts. A schema test compares the list
with the JSON contract. The example is a disposable fixture. Exclude it from
a product picker. Settings coordination checks all descriptions sharing the
runtime profile.

Use [discovery hints](INTEGRATION.md#select-discovery-sources) to filter
candidate paths. Stagehand controls which sources it can read, ordering,
grouping and consent. The Overtone transfer protocol and its writer checks
remain specific to the WuWa adapter. A discovery hint, custody requirement
or trial capability alone cannot qualify a game for that protocol.

The catalog selects the launch validators. [WuWa](../src/route/wuwa.rs) owns
its launcher metadata format, texture directories and Windows trial rules.
The common parser rejects malformed and misplaced tier switches even for a
title that accepts no tier. A trial requires its own explicit policy. Direct
starts retain their tokenized graphics checks. Routine manual Play binds
an unchanged deployment without saved rollback. Migration trials bind
a ready rollback instead. Their distinct authorization revisions share the
same reservation, dispatch and observation machinery.

The first supported local layout supplies the legacy receipt interpretation
and the acquisition default. Preserve this order. A fresh Stagehand install
explicitly selects Standalone. `Ensure` keeps an existing selection. Migration
and rollback each require their own [review](ONE-WAY-IN.md).

A ready explicit game-local [plan](PROTOCOL.md#review-changes) projects file
changes onto the observed slots for both games. The reversible layout policy
controls the extra approval binding and final inventory scan independently
of preview availability. Adding a preview leaves existing revisions valid.

## Separate observations from permission

A scan includes names that may conflict with a deployment. A receipt can claim
only supported runtime slots and approved add-on locations. Recovery checks
the whole journal against the same capabilities before starting either direction.
The release index supplies artifact data. It cannot grant destinations. Keep
the handoff v1 inventory stable when adding future slots.

The [legacy chain reader](../src/chain.rs) walks fixed components without
following directory links. Legacy adoption can preserve a parked tool.
Ownership transfer requires an exact released inventory and rejects any
unexpected sibling in the compiler backup chain. Rechecking after approval
and checking bytes again during the copy protect different parts of the operation.

The store controls registration and pending work. Read-only inspection and
recovery must remain available during interruption. Ordinary changes require a
settled record. Profile and binding edits also require local control.
The catalog records signed evidence. Deployment still requires a reviewed
plan, and startup requires a separate reservation. See [catalog reconciliation](CATALOG.md),
[ownership](CUSTODY.md) and [recovery](PLACEMENT.md).
