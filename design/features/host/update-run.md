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
- **HOSTOP-002** [property]: For every state that holds the run's invariant and every event, the step keeps it: a confirmed ready reply belongs to the pinned gateway, every phase from the status check on (and every claim resuming into one) has seen the commit, and Done carries a confirmed reply.
- **HOSTOP-003**: A host reinstalled under another gateway while the run waits on its flock to register is minted for again, never registered with the old gateway's credential.
  Required scenarios: reinstall-while-waiting

## Plan

- [x] `pure-core` Move the host decisions out of nessa-gateway into nessa-host-core, which has no I/O dependencies.
- [x] `fix-reprobe` A probe that moves the pin drops what the old gateway minted and confirmed.
- [x] `prove-step` Check HOSTOP-002 for one step from every state that holds the invariant, over every event, in a finite domain (two gateways, two versions, two builds).
- [ ] `model-reinstall-under-flock` Let the model's reinstall hold the flock, so its `LockedAnswer` can reach Registering with a confirmed reply. Today the model cannot reach the HOSTOP-003 sequence.

## Adversarial review

Writing HOSTOP-002 as an inductive invariant found the HOSTOP-003 bug: from
Registering with a confirmed reply, `Locked` -> Waiting -> `FlockFree` ->
Probing, and a probe naming another gateway moved the pin but kept the old
confirmation, so the run registered the old gateway's credential under the new
id. The TLA+ model missed it because only a dropped call of this run can hold
the flock there, and a drop ends the run. The model rule is still the design
check; the exhaustive step check is what covers the real code.

Kani was tried first. The step carries `String` identities, and one step from
an arbitrary state took CBMC 15 minutes (and more with symbolic string
contents), too slow for CI. Enumerating the same finite domain in a plain test
checks every state and event pair in about a second. It is a `[property]`
check, exhaustive for this domain only. Making the step generic over its
identity types would let Kani prove it for any values.

## Verification

- Exhaustive step check `prop_hostop_002` in `crates/nessa-host-core/tests/client/operation.rs`; with the re-probe fix reverted it fails, as does HOSTOP-003.
- Test `spec_hostop_003_reinstall_while_waiting` in `crates/nessa-host-core/tests/client/operation.rs`.
- Model rules checked by the state-models job's negative controls in `scripts/state-docs/probes/remote-host.mjs`.
