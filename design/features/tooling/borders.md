# Borders and build times

## User intent

Saurav asked on 2026-12-23 for shorter builds and a smaller reach for every
change, by separating concerns, hexagonal design and dependency inversion
([issue 2634](https://github.com/nessalabs/nessa-agent/issues/2634)). A border
that only a document describes is crossed again within weeks. So each one is
checked, on the computer and in CI, and the message says what to do instead.

## The layers

```text
composition   nessa-server, the desktop host, the phone bindings, programs
    |
  front       nessa-sdk, what other people embed
    |
 adapters     one store, agent program, cloud or gateway area each
    |
I/O tools     files, databases, processes, network: no word of the product
    |
 use cases    what Nessa does
    |
 helpers      pure, no I/O and no word of the product
    |
  ports       what a use case needs, in its own words
    |
  domain      values and rules
```

An arrow goes down only, so a use case never names a database. [`crate-layers.json`](../../../scripts/architecture/crate-layers.json)
gives every crate its layer:

- `beside` lists the crates of the same layer it may name.
- `only` is everything it may name, for a crate whose border is settled.
- `area` ties a crate to one area of the gateway.
- `whole` marks a crate that holds domain, use cases and infrastructure in one,
  such as nessa-artifacts. It may name I/O tools. `rust-boundaries.mjs` keeps
  its domain and use cases from naming its infrastructure.
- `expected` holds the crates that don't exist yet, with the piece that brings
  each.
- `outside` names the crates of other people that do I/O, such as reqwest, and
  parts of one by feature, such as `tokio/net`. They stand with the I/O tools.
- `toRemove` holds today's violations, each with the piece that removes it.
- `pieces` are the parts of issue 2634, by letter. `cloud` is the work on Nessa
  Cloud beside it.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| BORDER-001 | A crate names crates of a lower layer, and of its own only those listed beside it. One with a whole list names nothing else. | `[BORDER-001]` in `crate-layers.test.mjs` |
| BORDER-002 | Only the front and composition name an adapter. Tests may, in `[dev-dependencies]`. Build, optional and platform dependencies count like any other, except an optional one that only the features of BORDER-008 turn on. | `[BORDER-002]` |
| BORDER-003 | A crate of one gateway area names no crate of another area. | `[BORDER-003]` |
| BORDER-004 | Every crate of the workspace has a layer, the table names no crate that is neither here nor expected, and no list in it names a crate of a higher layer, or an adapter for an adapter. A crate that sits in the repository but not in its workspace can't be used, except a copy in `vendor/` that names no other crate. | `[BORDER-004]` |
| BORDER-005 | `toRemove` shrinks. An entry whose dependency is gone fails until it is taken off. An entry that comes needs one that goes, with three exceptions: a crate that arrives in the change may bring its own; `nessa-gateway` may name an area's crate from the change that puts the first code in it, for piece P, until its handlers have followed; and code that moves to another crate may take one along, which names in `movedFrom` the crate it came from. An entry can be taken along once in a change. | `[BORDER-005]`, compared with the base of the pull request |
| BORDER-006 | A use case names no I/O tool unless its crate is marked `whole`, and no crate can become `whole`. A `whole` crate that gets a new name keeps the mark, with its old name in `movedFrom`. One that is split doesn't share it. | `[BORDER-006]`, compared with the base too |
| BORDER-008 | `test-support` and `contract-tests` lend test code to other crates' tests, so no manifest builds a program with them: only `[dev-dependencies]` and the dependencies of BORDER-002's exception ask for them, and no other feature turns them on. nessa-sandbox's two stand-in programs are asked for by name, with `--features contract-tests`. | `[BORDER-008]` in `test-features.test.mjs` |
| BORDER-009 | No crate takes in a source file of another crate, by `#[path]` or `include!`. Today's are listed in [`crate-includes.json`](../../../scripts/architecture/crate-includes.json), each under `tests` or `benches`, or a `#[path]` with `#[cfg(test)]` right above it. That none joins the list, or changes its name in it, is for the reviewer. | `[BORDER-009]` in `crate-includes.test.mjs` |
| BORDER-010 | A listed file may carry the number of files that lean on it, found by `crate::` and a name in `modules`. The number only falls, and at none the file is taken out. No entry carries one yet; the conversation stores bring the first. | `[BORDER-010]`, compared with the base of the pull request |
| BORDER-011 | A crate below the I/O tools names no crate or part in `outside`, unless it is `whole`. Today's uses are in `toRemove`, under BORDER-005. A name that joins `outside` may bring the uses it finds into `toRemove`. | `[BORDER-011]`, compared with the base of the pull request |
| BORDER-012 | Every method with a handler in an area's crate is on the areas' list, `answered_by_areas!` in [`areas.rs`](../../../crates/nessa-gateway/src/product/areas.rs), so the socket can't still answer it the old way. The handlers that wait to be connected are in [`area-handlers.json`](../../../scripts/architecture/area-handlers.json), which only shrinks. | `[BORDER-012]` in `area-handlers.test.mjs` |

`node scripts/check-architecture.mjs` runs them, which `just test ci` and the
`gateway-contract` job in CI both do.

## The client's folders

`packages/nessa-client/src` has layers too. A folder imports what is to its
left, and only entrances wire a transport in:

```text
generated <- domain, protocol <- ports <- application <- presentation
                                    ^
                                    +---- transport

entrances, composition and index.ts import anything
```

`protocol` and `composition` are today's folders. The piece that builds the
client's inside moves them away.

| ID | Rule | Check |
| --- | --- | --- |
| BORDER-007 | A folder imports only its allowed folders, types included, and only a transport or an entrance imports a Node module or a name worked out while running. A new folder needs a place first. Today's exceptions are in `NOT_YET`, and one that is gone must leave it. That none joins, and that a listed file imports no more from its listed folder, is for the reviewer. Generated files are left to their generator. | the ESLint rule `nessa/client-layers`, `[BORDER-007]` in `client-layers.test.mjs` |

## What an edit costs

A crate that is edited is compiled again, and so is every crate that depends on
it, directly or through others. `just rebuild-cost [crate...]` counts those
lines. [`rebuild-budgets.json`](../../../scripts/architecture/rebuild-budgets.json)
holds the limit for each kind of edit, and the goal with the piece that reaches
it. The limits began 3% over the count of 2026-12-23, so ordinary work fits.
Each piece lowers its own when it merges. The reviewer checks that, and any
limit that is raised or taken off. A crate
without a limit there has none.

`just rebuild-time <crate or file>...` makes one real edit, times `cargo check`
and `cargo build` of nessa-server and takes the edit back. It is for people. CI
doesn't run it, because times on shared machines differ too much. If the command is
killed outright, the edit stays: look for `REBUILD_TIME_EDIT`. Choose a crate
that nessa-server uses, or there is nothing to compile.

| ID | Rule | Check |
| --- | --- | --- |
| REBUILD-001 | An edit costs the lines under `src` of the crate and of every crate that reaches it, each once. Test dependencies don't count, but test code under `src` does. | `[REBUILD-001]` in `rebuild-cost.test.mjs` |
| REBUILD-002 | A crate over its limit fails the architecture check, and so does a limit that isn't a number or an empty list. | `[REBUILD-002]` |
| REBUILD-003 | When the crate that an edit moves to holds code, more than 100 lines, the limit has to move there. | `[REBUILD-003]` |
| REBUILD-004 | The report shows each crate asked for, with its limit and goal. | `[REBUILD-004]` |
| REBUILD-005 | Only the compiles after the edit are timed. The edit is taken back, also when a compile fails, and work saved in the file meanwhile is kept. When it can't be taken back, the command fails and says so. | `[REBUILD-005]` in `rebuild-time.test.mjs` |

## How big a crate may grow

No workspace crate may exceed 20,000 lines of Rust under `src`. Existing crates
already above that limit are grandfathered in
[`crate-size-budgets.json`](../../../scripts/architecture/crate-size-budgets.json)
at their current line counts, and those limits may only fall.

| ID | Rule | Check |
| --- | --- | --- |
| SIZE-001 | Every workspace crate stays at or under 20,000 lines of Rust under `src`, except those listed in `crate-size-budgets.json`, each held to its own limit. | `[SIZE-001]` in `crate-size.test.mjs` |
| SIZE-002 | `crate-size-budgets.json` is a non-empty JSON object mapping workspace crate names to positive whole-number limits; a crate no longer in the workspace must be taken off, and missing or malformed JSON fails closed. | `[SIZE-002]` |
| SIZE-003 | Limits only fall against the base branch: no existing limit may rise, no new limit above 20,000 may be added (except a crate renamed via `movedFrom` in `crate-layers.json`, which carries over its previous limit and still may not raise it), a missing or corrupt base fails closed, and a crate still in the workspace may leave the list only if it was grandfathered above 20,000 and is now at or under 20,000. | `[SIZE-003]`, compared with the base of the pull request |
| SIZE-004 | Failure messages name the crate's manifest (such as `src-tauri/Cargo.toml`) or `crate-size-budgets.json`, actual and allowed line counts, and tell the author to split code out instead of raising the limit. | `[SIZE-004]` |

## When it fails

- **Must not depend on.** Write what the crate needs as a trait it owns, let an
  adapter answer it, and wire the two in nessa-server.
- **Has no layer.** Add the crate to `crates` with the lowest layer that fits.
- **Has a handler here, but the gateway still answers it elsewhere.** Add the
  method to `answered_by_areas!` and delete the old handler in the same change.
- **Take it off.** The change removed a violation. Delete its line.
- **Over its limit.** Look at what `just rebuild-cost <crate>` says. If a new
  crate depends on this one, give it a port in a smaller crate. If the code only
  grew, raise the limit in the same change and say so.
- **Over its crate size limit.** Split code out into a smaller crate instead of
  raising or adding a limit in `crate-size-budgets.json`.
- **The border itself is wrong.** The lead of issue 2634 changes the table.

## Not covered

- Dependencies between modules inside one crate. `rust-boundaries.mjs` holds a
  few of them.
- A change of the table itself, such as a longer `beside` or another layer. The
  reviewer and the lead of issue 2634 hold that.
- An outside crate that does I/O and isn't in `outside` yet, one that `[patch]`
  in `Cargo.toml` replaces with a folder, and files, sockets and programs opened
  with Rust's own `std`. The reviewer looks for these.
- A use written in the same change that puts its crate in `outside`. The
  comparison takes it for one that was there.
- An area's handler that is written through another name for `Handle`, and a new
  name for a method that still waits in `area-handlers.json`: connect it first.
- What a crate reaches through others. `rust-dependency-graphs.mjs` refuses a
  few of those for the crates that phones and other clients build.
  `core-crates.mjs` keeps `nessa-*-core` crates free of any dependency.
- The use cases of a `whole` crate naming an I/O tool directly.
- `--features` on a build command that turns on test code.
- A use of a listed file through `super::` or an alias, which BORDER-010 doesn't count. It does count a program or test of its own whose `crate::` names a module of the same name.
- Crates of other repositories, such as nessa-sync and event-stream.
- Crate size counting covers `.rs` files under `src/` (including inline
  `#[cfg(test)]` modules), not `tests/`, `benches/`, or `examples/`.
- A crate given an explicit cap at or under 20,000 lines in
  `crate-size-budgets.json` cannot have that entry removed in a later PR while
  it stays in the workspace (SIZE-003 closes the delete-to-loosen loophole,
  including across a `movedFrom` rename), so lowering a cap to 20,000 or below
  is a one-way ratchet unless the crate is removed.
- Renaming a crate via `movedFrom` in `crate-layers.json` carries over its
  previous crate and file size limits only when the old crate existed on base
  and is gone now and the new crate did not exist on base; the carried-over
  limit may only stay the same or fall.
- JavaScript's `JSON.parse` keeps the last value when a JSON object repeats a
  key; reviewers and formatters catch duplicate keys in
  `crate-size-budgets.json`.
- The comparison is with the base of the pull request in CI, and on a computer
  with the nearest of `main` and the build branches it has fetched. A merge
  queue compares with `main`, and a push with nothing.

## Plan

- The check reads one table and one list of dependencies, with no order or
  waiting in it, so it has tests of every kind of refusal and no model.
- O(crates + dependencies), on the `cargo metadata` answer the architecture
  check already has.
