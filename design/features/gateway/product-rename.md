# Renaming the gateway's API by script

## User intent

Saurav approved one clean rename of the API before there are plugins by others
(2026-12-23). The names are in
[`names.json`](../../../protocol/product/names.json), and
[one set of names](product-names.md) explains them. The rename touches thousands
of places in Rust and TypeScript, while other work goes on in the same files. So
a script does it, from the table. When a name changes, the script runs again. Other
work that still has today's names runs it on its own branch, before it is merged.

- Work: [nessa-agent#2634](https://github.com/nessalabs/nessa-agent/issues/2634),
  piece X.

## How it works

```mermaid
flowchart LR
  T[names.json] --> P[Plan: what each present name becomes]
  C[Contract as it is] --> P
  P --> N[Contract with the new names]
  N --> G[Generate the code, in a copy]
  G --> D[Compare old and new generated code, word by word]
  D --> TS[TypeScript's own rename]
  D --> RA[rust-analyzer's own rename]
  P --> X[List of names in text]
  TS --> E[One set of edits]
  RA --> E
  X --> E
  E --> W[Write, or only report]
```

- **The plan** comes from the table and the contract together. The contract says
  which name each thing has now, so the script works on a tree with today's names,
  with names from an earlier table, or with both.
- **The generator says what follows.** A field `conversationId` is
  `conversation_id` in Rust, and a method has an enum variant. Only the generator
  knows such rules. The script generates the code with the old and the new
  contract. Where the two differ in a declared name, that name is renamed. A
  change to the generator needs no change here.
- **The compilers find the uses.** TypeScript's language service and rust-analyzer
  rename each declaration, as an editor does. A local variable that happens to
  have the same word is left alone: `{ conversationId }` becomes
  `{ sessionId: conversationId }`.
- **Text is listed.** A method's name in a string, a field's name in untyped JSON
  and prose are no names to a compiler. Any old name with a dot, an underscore or a
  capital inside it is found wherever it stands. One plain word, such as `hooks`, is
  found only between quotes. The socket's address counts as a name.
- **Only one kind of text is sure:** quotes or backticks with a method's or event's
  name in them and nothing else, unless a permission or a Cedar action has the same name. A name inside
  a longer text can be part of a stored id, so it is asked about. Each match that isn't
  sure needs a line in `decisions.json`, which says by path and word to rename it or to
  keep it. Without one, nothing is written. A field that keeps its name in one type and
  changes in another needs the new name in that line too. Reviews, decision records and
  evidence say what was, so they keep their words.
- **Some code no compiler reads**: scripts in plain JavaScript, Swift, HTML, and
  packages outside the three TypeScript projects. There the names in the code itself
  are listed as well.
- **Some typed code has no type for a name.** `request(method, { conversationId })`
  takes any params, so the type check stays green with an old key. TypeScript says
  which keys and reads have no declared property behind them (`untyped`), and which
  belong to a type that isn't generated (`copy`). Both are listed.
- **The start of a name** is listed too. A guard such as `starts_with("session.")`
  would let everything through after the rename, without an error.
- **The other protocol stays.** `protocol/manifest.json` and what is generated from it
  belong to the transport. The script doesn't touch those files.
- **When the contract has only new names**, the script lists what is left of every old
  name that the contract no longer uses, by the same rules, and asks TypeScript again.
  It doesn't start rust-analyzer: an old name in Rust code no longer compiles. It fails
  when it finds one without a decision to keep it.

## Running it

```sh
node scripts/rename-product.mjs --dry-run --report /tmp/rename.json
node scripts/rename-product.mjs
node scripts/rename-product.mjs --from <commit with an earlier names.json>
```

It reads the last commit, so commit first. When files change while it runs, it writes
nothing. It needs `rust-analyzer`
(`rustup component add rust-analyzer`), about 11 GB of memory and a quarter of an
hour. The report has every edit and every undecided match with its line.

A path in `decisions.json` is a glob. `**` doesn't cover folders that start with a
dot, so `.github/**` and `.claude/**` need lines of their own.

rust-analyzer reads the code for the computer it runs on. Code only for macOS or
Windows isn't renamed on Linux. It fails to compile in CI, and a person changes it
there. What rust-analyzer couldn't load is printed when it starts.

To bring in a branch that still has today's names, run the script on that branch
first and then merge. Both sides then have the new names.

## What stays for a person

- **Copies of the API's shapes.** Code that declares a type of its own with the
  same fields as an API type keeps its field names, because to a compiler it is
  another type. In TypeScript they are listed. In Rust they are not: a struct that
  writes the same JSON by itself is found by the tests that send it.
- **The examples outside the workspace**, `crates/nessa-sdk/examples/outside` and
  `outside-server`, which rust-analyzer doesn't load. CI builds them.
- **Values.** `"channel"` as the kind of a share becomes `"project"`, and
  TypeScript can't tell it from another `"channel"`. Those are listed. A code that is
  the key of a typed table is listed when it has an underscore.
- **Codes that became one.** Code that treats two merged codes in two ways needs
  a choice.
- **Sentences.** Prose in comments, documents and messages that says
  "conversation" is not a name, and isn't touched. The descriptions in the contract
  itself are not touched either, also where they name a method or a code, and the
  script does not list them.

## Requirements

- **RENAME-001**: The plan has one new name for each thing in the contract. A method or event the table doesn't know, a value the contract lacks, or a thing that has both its old and its new name stops the script. A type or field without a row keeps its name.
  Required scenarios: todays-names, earlier-table, both-at-once, unknown-thing, two-names
- **RENAME-002**: The contract keeps its shape and its order. A field is renamed by the type it is in, also in samples, so `revision` can become `ifRevision` in one type and stay in another. A code is renamed by the enums the method gives. A code that says something of its own beside it becomes a shared code only when the shared code says the same, and its shape then goes.
  Required scenarios: field-by-type, nested-and-referenced, samples, merged-codes, shared-errors, method-facts, refusal-details, time-limit-params, areas, follow-changes, one-name-twice
- **RENAME-003**: Every declared name that differs between the old and the new generated code is renamed, and nothing else. Code that differs in more than names stops the script.
  Required scenarios: declarations, comments-left, other-difference
- **RENAME-004**: Every use a compiler can see gets the new name, and code that only shares the word doesn't. Two different new names for one place stop the script.
  Required scenarios: typescript-uses, same-word-elsewhere, shorthand, re-exports, unread-file, rust-uses, disagreement
- **RENAME-005**: Every match in text is renamed or kept by a decision that is written down. An undecided match stops the script. A decision that matches nothing, isn't well formed, or names something that isn't one of the new names is refused.
  Required scenarios: method-in-string, permission-of-the-same-name, the-other-protocol, every-kind-of-text, every-row, code-no-compiler-reads, untyped-in-typescript, prefix, wrong-decision, records, undecided, stale-decision
- **RENAME-006**: A second run changes nothing, and fails when an old name is left without a decision to keep it. A run from an earlier table ends with the same contract as a run from today's names.
  Required scenarios: twice, old-names-left, by-way-of-an-earlier-table
- **RENAME-007**: A dry run writes nothing and lists every edit it would make. A run that stops, also because a file can't be formatted, has written nothing.
  Required scenarios: dry-run, stopped-run
