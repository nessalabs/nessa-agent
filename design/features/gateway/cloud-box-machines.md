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
- **BOXMACHINE-002**: The cloud's good answer is saved before the machine is used. A machine that was used is deleted only when the person asks for it. A machine that Nessa made for a thread is the exception: it goes with the thread, by [AWAY-003](../agents/away-threads.md#requirements). One that never had a good answer saved is given up only after a refusal that doesn't pass, or when several machines carry its key. Only the machine whose id was saved is used as the box, never another one with its key.
  Model rules: gateway-cloud-box-machine#UsedOnlyAfterSaved, gateway-cloud-box-machine#SameMachine, gateway-cloud-box-machine#WorkGoesOnlyWhenAsked
  Proof: `proof_boxmachine_002`
- **BOXMACHINE-003**: A box says that it is being removed before its key is given up, and goes on with the removal after a restart. It is said to be gone only when its own account answered that nothing has the key.
  Model rules: gateway-cloud-box-machine#GoneIsTrue, gateway-cloud-box-machine#GivenUpIsSaidFirst, gateway-cloud-box-machine#RemovingGoesOn
  Proof: `proof_boxmachine_003`
- **BOXMACHINE-004**: One place per cloud account lists its machines, and deletes those whose key was given up, however long ago. It touches no other machine.
  Model rules: gateway-cloud-box-machine#GivenUpIsSwept, gateway-cloud-box-machine#OthersUntouched
  Proof: `proof_boxmachine_004`
- **BOXMACHINE-005**: A box keeps the cloud account it was made with. With another account connected, or none, nothing is asked about it, and it reads "made with an account that isn't connected", never gone. Where a cloud's key names no account, the [state page](../../../docs/state/services/gateway/cloud-box-machine.md#another-account) says what counts.
  Required scenarios: nothing-is-asked-on-another-account, disconnected-is-not-gone, a-new-key-of-the-same-account-is-recognised, a-box-not-found-by-a-new-key-is-never-gone, an-entry-is-taken-off-without-giving-up-the-key
- **BOXMACHINE-006**: Every removal is recorded with the key, the cloud, why, and who began it (the person, or Nessa), before the key is given up, and again with how it ended. That holds for the sweep too, and for a removal that fails.
  Required scenarios: a-removal-is-recorded-before-and-after, a-removal-that-fails-is-recorded, a-sweep-that-fails-is-recorded, nothing-is-given-up-without-a-record, no-box-leaves-the-list-without-a-record, a-sweep-says-deleted-only-once-it-is
- **BOXMACHINE-007**: A refused machine is asked to stop. Until the cloud says that it rests, the box's row says "May still run", and the note under the list says that boxes cost money while they run. "May run" is saved before a machine is started. A machine that lost its key is never called gone or asleep.
  Required scenarios: a-refused-machine-is-stopped-and-says-so, a-wake-that-failed-halfway-leaves-a-box-that-can-be-put-to-sleep, a-machine-that-never-started-is-not-said-to-run, a-machine-that-starts-late-is-said-to-run, a-second-wake-is-given-its-own-time-to-start, a-box-started-elsewhere-is-put-to-sleep, a-machine-without-its-label-is-never-said-to-sleep, a-machine-without-its-label-is-not-called-gone, a-refused-box-on-its-way-out-gives-no-reason
- **BOXMACHINE-008**: A person can't remove a box that a project lives on. When Nessa gives up a machine for which no good answer was saved, the box keeps its name and its project, and "Try again" gets it a new machine.
  Required scenarios: a-projects-box-is-not-removed
- **BOXMACHINE-009**: Every answer of a cloud has one code and one meaning on the screen, from the table below. "Nothing was changed" is said only where `applied()` is `No`.
  Required scenarios: each-answer-of-a-cloud-has-a-code-and-says-what-changed
- **BOXMACHINE-010**: A box whose machine is refused or gone, or was never settled, stays on the list with its state, its cloud's name for the machine, and what it may hold. So do machines that Nessa can't place.
  Required scenarios: a-machine-that-is-gone-keeps-its-entry, what-costs-money-stays-on-the-screen
- **BOXMACHINE-011**: An answer that isn't clear is asked for again with the same key a few times. Then the person is told, and "Try again" goes on with the same key.
  Required scenarios: lost-answers-make-one-machine, try-again-goes-on-with-the-same-key, try-again-while-the-first-machine-goes-makes-no-second-box, one-machine-however-the-cloud-answers
- **BOXMACHINE-012**: Before Nessa saves a key or asks for anything, it reads the cloud's `limits()`. A cloud that can't connect, or can't make the size a box asks for, is asked for nothing. The person reads that nothing was changed. The same holds when Nessa can't get the release it sets boxes up with: the person reads that no machine was made.
  Required scenarios: a-cloud-that-cannot-connect-is-asked-for-nothing, a-build-without-a-release-makes-nothing, the-limits-are-read-again-before-a-second-try
- **BOXMACHINE-013**: The account is listed at the start, 2 minutes after a removal, and every 30 minutes while the cloud is connected. After a failed list it waits longer each time, up to 30 minutes. A failed list is never read as an empty account, and the person sees that machines may be missing. The same holds when the saved sign-ins are locked: machines already listed stay on the screen. The same holds when Nessa can't read its own list of boxes.
  Required scenarios: the-account-is-listed-again-after-a-removal-and-from-time-to-time, a-failed-list-is-never-an-empty-account, the-list-of-another-account-is-not-shown, a-look-in-between-keeps-the-one-after-a-removal, a-locked-vault-hides-no-machine
- **BOXMACHINE-014**: Each machine on an account gets one row of [the state page's table](../../../docs/state/services/gateway/cloud-box-machine.md#each-machine-on-the-account-is-somebodys). An extra machine is told on its box.
  Required scenarios: an-extra-machine-is-told-on-its-box
- **BOXMACHINE-015**: A Nessa built for development can be given a file, `NESSA_TEST_BOXES`, that names a build which isn't published and how long a machine may run. That build is carried to each new machine over its connection, and the cloud itself stops the machine after that time, also when Nessa is gone. Its disk stays until someone deletes the machine, and a wake starts the time again. A file without that time, one that can't be read, or one that names a missing build stops the start. A released Nessa never reads it.
  Required scenarios: a-test-build-is-carried-to-the-machine, the-cloud-is-asked-to-stop-a-test-machine, a-test-file-names-the-release-and-the-age, only-a-development-build-reads-the-test-file
- **BOXMACHINE-016**: A box that somebody here is using is not woken again for the next step. They all get the one connection, until none of them holds it, it is lost, the box is asked to sleep, found at rest or being removed, or somebody reaches for it while another account is connected. Once ended, it isn't shared again. Each step asks for the box again, so a box that may no longer be used is refused between two steps. Nothing about the box is compared again for a connection that is shared: a label that goes missing meanwhile is found by the look at the account's machines. A connection in use that turns out to be dead is replaced once, at once; a fresh wake that fails is not repeated.
  Required scenarios: a-box-in-use-is-not-woken-again, a-lost-connection-is-not-handed-out-again, a-box-that-was-put-to-sleep-is-woken, a-box-found-at-rest-is-woken, a-box-on-another-account-ends-the-sharing, a-wake-from-the-app-leaves-the-connection-in-use, a-dead-connection-in-use-is-replaced-at-once, a-fresh-wake-that-fails-is-not-tried-again

## What the person reads

| Answer | Nothing changed? | Words, and what they can do |
|---|---|---|
| `InvalidInput`, `NotOffered` | Yes | This cloud can't make that box. Nothing was changed |
| `NotRunning` | Not said | The box isn't running yet. Try again |
| `Held`, `MoveEnded` | Not said | The box is being moved. Try again later |
| `Unauthorized` | Not said | The cloud no longer accepts this sign-in. A box that was running may still run and cost money. Sign in again |
| `Funds` | Not said | The cloud account has no money or room left for this. A box that was running may still run. Open the cloud's site |
| `EnvironmentUnavailable` | Not said | The cloud account isn't ready to make boxes. Try again |
| `ProvisioningUncertain`, `Timeout`, `Provider` | Not said | The cloud didn't answer clearly. A machine may exist, and Nessa keeps looking. Try again, or remove it |
| `Ambiguous` | Not said | The cloud has more than one machine for this box, and each may cost money. If a good answer was saved: they are kept, and removing the box deletes all of them. If not: Nessa removes them |
| `AdmissionRejected`, passing | Not said | The machine is still being set up. Try again |
| `AdmissionRejected`, for good | Not said | The machine isn't what Nessa asked for. If a good answer was saved, it is kept and may hold work: try again or remove it. If not, Nessa removes it |
| `Missing`, about a box's machine | Not said | The cloud no longer has this machine. Remove the entry |
| Nessa has no published release to set a new box up with, or can't read it, before anything is asked | Yes | A new box needs Nessa's published version, and Nessa couldn't get it. No machine was made |
| Setting Nessa up on a machine that was made fails | Not said | Nessa couldn't set the box up. Its machine is there and costs money. Try again, or delete the box |
| `Missing`, before one is made | Not said | The cloud no longer has the system Nessa starts boxes from. Update Nessa |
| `KeyRetired` | Not said | While the box is removed: it is being removed. When a first machine is asked for: no clear answer, and "Try again" gets a new key |
| Nessa finds the machine without its key | Not said | The machine no longer carries Nessa's label. Delete it on the cloud's site; it costs money until then |
| `Records` | Not said | Nessa couldn't read its own records. A machine may exist. Try again |
| `KeyTaken`, `TooLarge` | Not said | Only snapshots answer these, and a box takes none. They read as an unclear answer |

The SDK says `applied()` is `No` for `NotRunning`, `Held` and `MoveEnded` too, but
only about its last request. A wake that gets one of them has already recorded and
asked for more, so Nessa doesn't say that nothing changed.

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
whose these are. They may cost money." Nessa never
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
- [x] `one-way` One adapter over `IMachines` for Boat and Agent37, the box's account, and the record of removals. The `Provider` port has no way to make a machine any more. Comes together with `sweep`, because the old boxes leave the list here and are shown again there.
- [x] `errors` The states, codes and words.
- [x] `limits` What a cloud can do is read before anything is made. The screen doesn't read it: Boat and Agent37 both can, and a second check there would be a second answer to the same question.
- [x] `sweep` The sweep, and other machines on the account.
- [x] `stories` Stress stories with the stand-in cloud being slow, away, refusing and losing answers.

## Left out

- Making a real machine in the checks. It costs money and is Saurav's decision: [how it is run](../agents/away-threads.md#left-out).
- Moving a box between clouds.
- A second attempt with a new key without asking. The person taps "Try again",
  so one tap never pays for two machines.

## Verification

- The tests named `spec_boxmachine_<number>_<scenario>` in `nessa-gateway-machines` and `nessa-gateway`, and the proofs in `nessa-cloud-box-core`.
- Evaluation stories `cloud-box-through-trouble` and `cloud-box-costs-stay-seen`, with a stand-in cloud on this computer that is slow, away, refuses, and loses an answer.
- The words and rows: `src/desktop/workspace/model/cloud-box.test.ts` and `src/desktop/settings/ui/gateways-tab.test.tsx`.

- State and model: [the machine of a Cloud Box](../../../docs/state/services/gateway/cloud-box-machine.md),
  with controls in `scripts/state-docs/probes/cloud-box-machine.mjs`.
