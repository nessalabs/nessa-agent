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
- `toRemove` holds today's violations, each with the piece that removes it.
- `pieces` are the parts of issue 2634, by letter. `cloud` is the work on Nessa
  Cloud beside it.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| BORDER-001 | A crate names crates of a lower layer, and of its own only those listed beside it. One with a whole list names nothing else. | `[BORDER-001]` in `crate-layers.test.mjs` |
| BORDER-002 | Only the front and composition name an adapter. Tests may, in `[dev-dependencies]`. Build, optional and platform dependencies count like any other. | `[BORDER-002]` |
| BORDER-003 | A crate of one gateway area names no crate of another area. | `[BORDER-003]` |
| BORDER-004 | Every crate of the workspace has a layer, the table names no crate that is neither here nor expected, and no list in it names a crate of a higher layer, or an adapter for an adapter. A crate that sits in the repository but not in its workspace can't be used. | `[BORDER-004]` |
| BORDER-005 | `toRemove` shrinks. An entry whose dependency is gone fails until it is taken off. An entry that comes needs one that goes, with two exceptions: a crate that arrives in the change may bring its own, and code that moves to another crate may take one along, which names in `movedFrom` the crate it came from. An entry can be taken along once in a change. | `[BORDER-005]`, compared with the base of the pull request |
| BORDER-006 | A use case names no I/O tool unless its crate is marked `whole`, and no crate can become `whole`. A `whole` crate that gets a new name keeps the mark, with its old name in `movedFrom`. One that is split doesn't share it. | `[BORDER-006]`, compared with the base too |

`node scripts/check-architecture.mjs` runs them, which `just test ci` and the
`gateway-contract` job in CI both do.

## When it fails

- **Must not depend on.** Write what the crate needs as a trait it owns, let an
  adapter answer it, and wire the two in nessa-server.
- **Has no layer.** Add the crate to `crates` with the lowest layer that fits.
- **Take it off.** The change removed a violation. Delete its line.
- **The border itself is wrong.** The lead of issue 2634 changes the table.

## Not covered

- Dependencies between modules inside one crate. `rust-boundaries.mjs` holds a
  few of them.
- A change of the table itself, such as a longer `beside` or another layer. The
  reviewer and the lead of issue 2634 hold that.
- A crate from outside the repository that does I/O, such as reqwest, or one
  that `[patch]` in `Cargo.toml` replaces with a folder.
- What a crate reaches through others. `rust-dependency-graphs.mjs` refuses a
  few of those for the crates that phones and other clients build.
  `core-crates.mjs` keeps `nessa-*-core` crates free of any dependency.
- The use cases of a `whole` crate naming an I/O tool directly.
- Crates of other repositories, such as nessa-sync and event-stream.
- The comparison is with the base of the pull request in CI, and on a computer
  with the nearest of `main` and the build branches it has fetched. A merge
  queue compares with `main`, and a push with nothing.

## Plan

- The check reads one table and one list of dependencies, with no order or
  waiting in it, so it has tests of every kind of refusal and no model.
- O(crates + dependencies), on the `cargo metadata` answer the architecture
  check already has.
