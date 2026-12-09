---
id: gateway-sandbox-provider-key
title: "One instance key at a hosted sandbox provider: one machine, one answer,
  retired for ever"
kind: statechart
status: implemented
parent: gateway
summary: "The Fly Machines adapter is idempotent by instance key: it names the
  machine key.name() and finds the key's machines by their metadata, deleted
  ones included. Two concurrent creates of a key, a lost create answer and a
  list that lags the provider's writes still leave one live machine, one answer,
  and a destroyed key that no later create brings back."
sources:
  - docs/state/tla/services/gateway/SandboxProviderKey.tla
  - crates/nessa-sandbox/src/infrastructure/fly.rs
  - crates/nessa-sandbox/src/infrastructure/fly/machines.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/SandboxProviderKey.tla
  config: tla/services/gateway/SandboxProviderKey.cfg
  steps:
    Begin: "The controller asks the adapter to create the instance key."
    Appear: "The provider's list catches up with a machine it made."
    Lookup: "The adapter lists the key's machines by metadata, deleted ones
      included: a destroyed one answers retired, a live one is the answer."
    Post: "The adapter asks the provider for the machine named key.name(); a taken
      name sends it back to the lookup, and the answer may be lost."
    Check: "After a delivered create the adapter lists the key again and, if the key
      was destroyed meanwhile, destroys its new machine and answers retired."
    Destroy: "The controller destroys the key: the adapter destroys every machine it
      lists."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-05T01:47:09.422Z
  config: tla/services/gateway/SandboxProviderKey.cfg
  modelDigest: 12a95039ba889511d436436c583112936ec149c5d58e702e0b61873aa7a57202
  states: 516
  held:
    - TypeOK
    - AtMostOneLive
    - AnswersAgree
    - NoCreateAfterRetire
    - RetiredAnswered
    - Witness
  broke: []
  unchecked: []
---
# One instance key at a hosted sandbox provider

The sandbox controller names every instance by its key
`{sandbox}-{inc8}-g{gen}` and asks the provider for it again whenever an
answer was lost. A hosted provider such as Fly Machines has no idempotency key
of its own, so the adapter makes one: the machine's name is `key.name()`, and
its metadata carries the key and its labels. Fly refuses a second live machine
with a name already in use; that is the one guarantee of a single machine per
key. Every adapter call finds the key's machines by listing on metadata, with
deleted machines included, so a destroyed key is still seen.

```mermaid
stateDiagram-v2
    [*] --> Lookup: create(key)
    Lookup --> Retired: a destroyed machine carries the key
    Lookup --> Answered: a live machine carries the key
    Lookup --> Post: none listed
    Post --> Check: the provider made the machine
    Check --> Answered: no destroyed machine carries the key
    Check --> Retired: the key was destroyed meanwhile; the new machine is destroyed
    Post --> Uncertain: the answer was lost (the machine may exist)
    Post --> Lookup: the name is taken (the list has not caught up)
    Post --> Unavailable: the name is still taken after the retries
    Retired --> [*]
    Answered --> [*]
    Uncertain --> [*]
    Unavailable --> [*]
```

## The adapters

`crates/nessa-sandbox/src/infrastructure/`:

- **`FlyMachinesProvider`** (`fly.rs`, the REST client in `fly/machines.rs`).
  One app per cell, one machine per key, named `key.name()`; the metadata
  (`labels.rs`) carries the key and the spec's labels, and every call lists
  on it with deleted machines included. A call that failed before it was sent
  is `Unavailable`; a change whose answer was lost, or that Fly answered 5xx,
  is `Uncertain`, and so is any failure after a change took effect (the check
  after a create, the second delete of a destroy). Fly's states read as the port's: `started` is Running,
  `stopping`/`suspending` Stopping, `stopped`/`suspended`/`failed` Stopped,
  `destroying`/`destroyed` Gone, anything else Starting.
- **Secrets never pass through a hosted adapter.** An `EnvValue::Secret`
  becomes a Fly app secret named `secret_variable_name(ref)`
  (`NESSA_<scope>__<name>`, every character other than a lower-case letter or
  digit escaped, so two references never share a name), mapped into the
  machine's process, which ignores every other app secret. Whoever holds the
  value writes that app secret.
- **Snapshots are runner archives.** `SandboxProvider::snapshot` runs the
  runner's `archive` command (Fly: the Machines exec API; local: directly),
  which reaches the runner's one snapshot handler, the same one the leader's
  `snapshot` frame reaches; both quiesce the runner. The runner uploads to a
  `SnapshotBlobs` address, and a restore boots the runner with
  `NESSA_RESTORE_URL` and `NESSA_RESTORE_SHA256`. `runner_cli.rs` is the one
  owner of the command line's words, answers and exit codes; the runner prints
  through it. A snapshot is named by the upload it was written to:
  `PresignedUpload.id` is the blob's id, and the returned `SnapshotRef.id` is
  that id, whether the leader supplied the upload or the provider asked
  `SnapshotBlobs` for one. `SnapshotBlobs` and `SecretSource` stand in for P2-3's
  `BlobStore` and read-only `SecretStore` handle until those land.
- **Every spec field reaches the instance, or the create is refused.** An
  adapter never accepts a field it cannot carry out. Fly sizes the root disk
  from `config.rootfs.size_gb` (up to `FlyConfig.max_disk_gib`) and gives
  whole shared CPUs and memory in 256 MiB steps, so a disk above the ceiling,
  a part of a CPU or memory off that step is `SizeNotOffered`. The fake-API test
  `every_spec_field_reaches_the_machine_or_is_refused` destructures
  `SandboxSpec` without `..`, so a new field fails to compile until the test
  says where it goes.
- **The runner gets the spec's egress rules.** `spec.egress` reaches the
  runner as `NESSA_RUNNER_EGRESS`, a sorted JSON list of `{host, port}`
  (`runner_cli::egress_value`, read back by `runner_cli::egress_rules`); with
  egress `InsideOnly` the runner's nftables admits its own uid only to those
  hosts (contract case 8). The provider sets that variable and the two restore
  variables (`runner_cli::provider_environment`), so a spec that names any of
  them is `InvalidSpec`.
- **The boot environment is stored whole, and the runner restores once.**
  Everything the runner boots with, the restore variables included, is kept
  where a later `start` reads it (the machine config on Fly, `instance.json`
  locally), so a first boot that failed still restores on the next start. The
  runner writes the restored archive's sha256 to `runner_cli::RESTORED` under
  its root and skips a restore whose sha256 is already there, so a restart
  never restores over later work. Fly keeps the root disk across a stop
  (`rootfs.persist = always`), as the local folder does.
- **A local runner is known by its pid and start time.** `runner.pid` holds
  the pid and the start time `ps` reports for it, so a host that restarts
  after its predecessor died (and could not take its children with it) still
  finds, stops and kills the runners that predecessor left. A pid reused by
  another process has another start time and is not mistaken for the runner;
  a destroy whose kill does not take is `Uncertain`, never `Confirmed`.
- **Paths handed to another process are absolute.** `LocalProcessProvider`
  and `FileSnapshotBlobs` resolve their folders when they are built, and the
  runner is started without a working directory of its own, so `--root`, the
  archive and the `file://` addresses name the same place in every process.
- **An archive has its own time budget.** The exec that runs `archive` waits
  `archive_timeout` plus one call timeout, not the call timeout alone.
- **A repeated create or restore answers its instance first.** A restore
  reads the key before it asks for the snapshot's download address, so a
  retry after the snapshot was deleted still answers the key's machine (or
  `KeyRetired`) rather than `NotFound`; the contract's case 1 checks it on
  every provider.
- **`LocalProcessProvider`** (`local_process.rs`; the process adapter is
  `local_process/process.rs`). An instance is `<root>/instances/<name>/`
  with `instance.json` (labels and environment references, never a value),
  `runner.pid` while its runner lives, and the runner's root `fs/`. A
  destroyed key leaves `<root>/retired/<name>`. One lock is held across each
  call. A list that meets labels it cannot read fails rather than leaving the
  instance out, since a restore destroys what `list_deployment` shows. As an
  ordinary user the runner cannot hold turns to its proxy, so egress is
  `None`.
- **Eval.** `nessa-local-sandbox-host` drives the local provider one JSON
  line at a time; `verification/eval/enterprise/local-sandbox-host.ts`
  starts it and reads the process table, and
  `verification/eval/enterprise/stories/sandbox-lifecycle-provider-and-gateway.ts`
  plays a sandbox's life through it.

## Rules

| Rule | What it means |
| --- | --- |
| `AtMostOneLive` | The key never has two live machines, however many creates race and however late the list is. The provider's name check is the authority; the adapter never decides it from a list. |
| `AnswersAgree` | Every create that answers a machine answers the same one. A create whose name is taken reads the key again rather than answering from its own guess. |
| `NoCreateAfterRetire` | After a destroy that saw every machine of the key, a machine made for it anyway (a create that looked the key up before the destroy) is destroyed again by that create before it answers. |
| `RetiredAnswered` | A create that starts after that destroy answers `KeyRetired` (contract case 2). |

The lookup's own retired answer (`RetireCheck`) is not a defence: the check
after the create already holds every rule without it. It saves making and
destroying a machine for a key that is already retired.

## What the model leaves out

A destroy that runs while a lost-answer create's machine is not yet listed
cannot see that machine (`destroyed = "partial"`). A destroy of a key with no machine leaves no
trace at Fly, so it retires nothing; the adapter answers a destroy that found
nothing `Uncertain`, and the controller's sweep
(`list_deployment`, [sandbox-lifecycle.md](sandbox-lifecycle.md) `Sweep`)
stops the machine once it is listed; the leader also refuses its runner's
hello ([sandbox-lost-wake.md](sandbox-lost-wake.md)). Fly keeps destroyed
machines in `include_deleted` lists; the key's incarnation in its name
(`NoRetiredKeyAsked`) is the authority that no wake asks for a destroyed key,
and the provider's refusal is a second line. The local-process provider keeps
a tombstone file per destroyed key and holds one lock across each call, so its
create has no race to model.

## Adversary actions

Each row is an action of the model that the design text gives an adversary
or a fault, the defence that stops it, and the negative control that removes
that defence and must break the named rule.

| Adversary action | Defence | Control | Breaks |
| --- | --- | --- | --- |
| `Post`: a second caller's create lands while the first machine is not yet listed | `NameUnique` | A provider that makes a second machine with a name in use | `AtMostOneLive`, `AnswersAgree` |
| `Post`: a create that looked the key up before the destroy lands after it | `CheckAfterPost` | A create that answers its new machine without listing the key again | `NoCreateAfterRetire` |

## Negative controls and witnesses

Probes in `scripts/state-docs/probes/sandbox-provider-key.mjs`.

| Probe | Expected to break |
| --- | --- |
| A provider that makes a second machine with a name in use | `AtMostOneLive`, `AnswersAgree` |
| A create that answers its new machine without listing the key again | `NoCreateAfterRetire`, `AnswersAgree` |
| Witness: a create answers a machine | `Witness` |
| Witness: a create after the destroy answers retired | `Witness` |
| Witness: a create meets a taken name | `Witness` |
