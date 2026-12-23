# The machines of Cloud Boxes

## User intent

A person asks for a Cloud Box once and gets one machine, however bad the network
is. While a machine may cost them money they see it, with what it may hold, and
they decide what happens to it. Nessa says "nothing changed" only when that is
true. The same way of asking serves every cloud.

Nobody has an older version of Nessa to keep working (Saurav, 2026-12-22).

## Requirements

- **BOXMACHINE-001**: A box saves its key before it asks the cloud, and is on the list from then on. A new key is taken only after the old one was given up. A second machine under a box's key, made by a request that arrived late, is told on that box.
  Model rules: gateway-cloud-box-machine#NothingCostsUnseen, gateway-cloud-box-machine#ExtraIsTold
  Proof: `proof_boxmachine_001`
- **BOXMACHINE-002**: The cloud's good answer is saved before the machine is used. A machine that was used is deleted only when the person asks for it. One that never had a good answer saved is given up only after a refusal that doesn't pass, or when several machines carry its key.
  Only the machine whose id was saved is used as the box, never another one with its key.
  Model rules: gateway-cloud-box-machine#UsedOnlyAfterSaved, gateway-cloud-box-machine#SameMachine, gateway-cloud-box-machine#WorkGoesOnlyWhenAsked
  Proof: `proof_boxmachine_002`
- **BOXMACHINE-003**: A box says that it is being removed before its key is given up, and goes on with the removal after a restart. It is said to be gone only when its own account answered that nothing has the key.
  Model rules: gateway-cloud-box-machine#GoneIsTrue, gateway-cloud-box-machine#GivenUpIsSaidFirst, gateway-cloud-box-machine#RemovingGoesOn
  Proof: `proof_boxmachine_003`
- **BOXMACHINE-004**: One place per cloud account lists its machines, and deletes those whose key was given up, however long ago. It touches no other machine.
  Model rules: gateway-cloud-box-machine#GivenUpIsSwept, gateway-cloud-box-machine#OthersUntouched
  Proof: `proof_boxmachine_004`

## Rules that come with the code

They get their numbers and scenarios with the step that builds them.

| Step | Rule |
|---|---|
| `one-way` | A box keeps the cloud account it was made with. With another account connected, or none, nothing is asked about it. Where a cloud's key names no account, the [state page](../../../docs/state/services/gateway/cloud-box-machine.md#another-account) says what counts. It reads "on another account", never gone |
| `one-way` | Every removal is recorded with the key, the cloud, why, and who began it (the person, or Nessa), before the key is given up, and again with how it ended. That holds for the sweep too, and for a removal that fails |
| `one-way` | A refused machine is asked to stop. Until the cloud says that it rests, the box says that it may still run |
| `one-way` | A box that a project lives on can't be removed by a person, as today. When Nessa gives up a machine for which no good answer was saved, the box keeps its name and its project, and "Try again" gets it a new machine |
| `errors` | Every `MachineError` has one meaning on the screen, from the table below. "Nothing changed" is said only where `applied()` is `No` |
| `errors` | A box whose machine is refused or gone, or was never settled, is on the list with its state, its cloud's name for the machine, and what it may hold |
| `errors` | An answer that isn't clear is asked for again with the same key a few times. Then the person is told, and "Try again" goes on with the same key |
| `limits` | A cloud is offered for a new box only if its `limits()` have a connection, the size a box asks for, and secret variables if the request has any |
| `sweep` | The account is listed at the start, 2 minutes after a removal, and every 30 minutes while the cloud is connected. After a failed list it waits longer each time, up to 30 minutes |
| `sweep` | Each machine on the list gets one row of [the state page's table](../../../docs/state/services/gateway/cloud-box-machine.md#each-machine-on-the-account-is-somebodys) |

## What the person reads

| Answer | Nothing changed? | Words, and what they can do |
|---|---|---|
| `InvalidInput`, `NotOffered` | Yes | This cloud can't make that box. Nothing was changed |
| `NotRunning` | Yes | The box isn't running yet. Try again |
| `Held`, `MoveEnded` | Yes | The box is being moved. Try again later |
| `Unauthorized` | Not said | The cloud no longer accepts this sign-in. A box that was running may still run and cost money. Sign in again |
| `Funds` | Not said | The cloud account has no money or room left for this. A box that was running may still run. Open the cloud's site |
| `EnvironmentUnavailable` | Not said | The cloud account isn't ready to make boxes. Try again |
| `ProvisioningUncertain`, `Timeout`, `Provider` | Not said | The cloud didn't answer clearly. A machine may exist, and Nessa keeps looking. Try again, or remove it |
| `Ambiguous` | Not said | The cloud has more than one machine for this box, and each may cost money. If a good answer was saved: they are kept, and removing the box deletes all of them. If not: Nessa removes them |
| `AdmissionRejected`, passing | Not said | The machine is still being set up. Try again |
| `AdmissionRejected`, for good | Not said | The machine isn't what Nessa asked for. If a good answer was saved, it is kept and may hold work: try again or remove it. If not, Nessa removes it |
| `Missing`, about a box's machine | Not said | The cloud no longer has this machine. Remove the entry |
| `Missing`, before one is made | Not said | The cloud no longer has the system Nessa starts boxes from. Update Nessa |
| `KeyRetired` | Not said | This box is being removed |
| `Records` | Not said | Nessa couldn't read its own records. A machine may exist. Try again |
| `KeyTaken`, `TooLarge` | Not said | Only snapshots answer these, and a box takes none. They read as an unclear answer |

What the cloud answers to a removal:

| Answer | What happens |
|---|---|
| `Removed` | Nessa asks once more, because a machine that lost its label can be left |
| `NotFound` | On the box's own account, the box is gone. A machine that still arrives is swept |
| `Pending` | The box stays at "being removed", and Nessa asks again |
| `Unkeyed` | The machine lost its label, so Nessa can't delete it. The box stays on the list with the cloud's id, says that it still costs money, and links to the cloud's site. Once the id is gone from there, so is the box |

## Boxes people have now

Their machines on Boat carry no key, and those on Agent37 carry one of the old
form. The new records are kept in a new place and the old ones aren't read, so
the old boxes leave the list of boxes. Their machines stay on the person's cloud
account and go on costing money. So every
machine that belongs to nobody Nessa knows is shown under "Other machines on this
account", until it is gone from there, with the cloud's id for it and a link to
the cloud's site.

On Boat the list gives only an id for a machine without a key, so an old box
looks like any machine the person made. The words say that: "Nessa can't tell
whose these are. One may be a Cloud Box from an older Nessa." Nessa never
deletes one.

## Who owns what

| Fact | Owner |
|---|---|
| What a box is, its key and what was saved about its machine | the box's record, one file per box |
| What an answer of the cloud means for the box, and whose a machine on the account is | `nessa-cloud-box-core` |
| The rules of keys, asking again and finding machines | `CloudMachines` in workspace-sdk |
| Which keys were given up | [`nessa-machine-keys`](machine-keys.md) |
| What a cloud can do | its adapter's `limits()` |
| When an account is listed | the sweep, one per connected account |
| The gateway inside the machine | [sleep](../../../docs/state/services/gateway/cloud-box-sleep.md) and [install](../../../docs/state/services/gateway/cloud-box-install.md), as today |

## Plan

- [x] `model` The box's machine as states, checked with controls.
- [x] `keys` The durable store of given-up keys, shared with team clouds.
- [x] `core` What each answer means for a box, and whose each machine is, decided with no I/O in `nessa-cloud-box-core` and proven with Kani. The proofs cover the decision. That it is saved and carried out in the right order is the model's and the step's tests' to show.
- [ ] `one-way` One adapter over `IMachines` for Boat and Agent37, the box's account, and the record of removals. The `Provider` port loses its ways to make a machine. Waits for the machines area to have its own crate. Not merged before `sweep` is, because the old boxes leave the list here and are shown again there.
- [ ] `errors` The states, codes and words.
- [ ] `limits` What a cloud can do decides what is offered.
- [ ] `sweep` The sweep, and other machines on the account.
- [ ] `stories` Stress stories with the stand-in cloud being slow, away, refusing and losing answers.

## Left out

- Making a real machine. It costs money and is Saurav's decision.
- Moving a box between clouds.
- A second attempt with a new key without asking. The person taps "Try again",
  so one tap never pays for two machines.

## Verification

- State and model: [the machine of a Cloud Box](../../../docs/state/services/gateway/cloud-box-machine.md),
  with controls in `scripts/state-docs/probes/cloud-box-machine.mjs`.
