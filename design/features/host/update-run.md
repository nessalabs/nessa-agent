# One host add or update run

## User intent

`nessa host add` and `nessa host update` install or update the gateway on a
host over ssh and register it on this laptop. A registration must always be
for the gateway the host is actually running, with a credential that gateway
minted, and only after the target version was committed and answered ready.

The run's decisions are one pure step, `Operation::apply` in
`crates/nessa-host-core`; the ssh calls around it are the shell. The
[state page](../../../docs/state/services/host/remote/remote-operation.md)
owns the chart and the TLA+ model.

## Requirements

- **HOSTOP-001** [model]: In the model of every interleaving of runs, drops, waits and reinstalls, a run is Done only after the target was committed, and the registered credential was minted by the gateway it is registered under.
  Model rules: host-remote-remote-operation#DoneAfterCommit, host-remote-remote-operation#CredentialOfIdentity
- **HOSTOP-002** [property]: For every state that holds the run's invariant and every event, the step keeps it: every phase from the status check on (and every claim resuming into one) has seen the commit, and Done carries a confirmed reply. What was minted, expected and confirmed lives inside the pin it belongs to, so a new pin cannot carry the old gateway's values and a new build cannot carry the old build's confirmation.
- **HOSTOP-003**: A host reinstalled while the run waits on its flock to register is checked again before it is registered: under another gateway it is minted for again, never registered with the old gateway's credential; under the same gateway with a new build, its credential is asked for ready again, never registered against the old build.
  Required scenarios: reinstall-while-waiting, rebuilt-while-waiting

## Plan

- [x] `pure-core` Move the host decisions out of nessa-gateway into nessa-host-core, which has no I/O dependencies.
- [x] `fix-reprobe` A probe that moves the pin drops what the old gateway minted and confirmed: the pin owns them.
- [x] `fix-rebuild` A status read naming a new build drops the old build's confirmation and reuses the credential already minted.
- [x] `prove-step` Check HOSTOP-002 for one step from every state that holds the invariant, over every event, in a finite domain (two gateways, two versions, two builds).
- [x] `model-reinstall-under-flock` Let the model's reinstall hold the flock, so its `LockedAnswer` can reach Registering with a confirmed reply. Negative controls keep the old confirmation after an identity change or a rebuild.

## Adversarial review

Writing HOSTOP-002 as an inductive invariant found the HOSTOP-003 bug: from
Registering with a confirmed reply, `Locked` -> Waiting -> `FlockFree` ->
Probing, and a probe naming another gateway moved the pin but kept the old
confirmation, so the run registered the old gateway's credential under the new
id. The original TLA+ model missed it because only a dropped call of this run
could hold the flock there. The model now lets a reinstall take the flock
independently and finish while the client waits.

Review then found the same class twice more: the minted credential and the
expected build were cleared field by field on a new pin, and a same-gateway
rebuild kept the old build's confirmation. Each fact derived from a gateway
now lives inside that gateway's pin, and the confirmation inside the build it
confirmed, so replacing the owner drops them by construction.

Kani was tried first. The step carries `String` identities, and one step from
an arbitrary state took CBMC 15 minutes (and more with symbolic string
contents), too slow for CI. Enumerating the same finite domain in a plain test
checks every state and event pair in about a second. It is a `[property]`
check, exhaustive for this domain only. Making the step generic over its
identity types would let Kani prove it for any values.

## Verification

- Exhaustive step check `prop_hostop_002` in `crates/nessa-host-core/tests/client/operation.rs`; its phase and event lists are matched without a wildcard, so a new variant does not compile until it is enumerated.
- Tests `spec_hostop_003_reinstall_while_waiting` and `spec_hostop_003_rebuilt_while_waiting` in `crates/nessa-host-core/tests/client/operation.rs`.
- Model rules checked by the state-models job's negative controls in `scripts/state-docs/probes/remote-host.mjs`.
