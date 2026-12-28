# Keys of machines that were given up

## User intent

A machine on somebody's cloud account costs money until it is deleted. The
request that makes one can arrive after Nessa already removed it, because its
answer was lost. Nessa must still find that machine and delete it, also after a
restart and also from another gateway of the same team. And a machine that was
given up must never be used again.

## Requirements

- **MACHINEKEYS-001**: A key that was given up is answered as given up, and no other key is, whatever the length of the list that is asked about. Giving up a key again changes nothing.
  Required scenarios: every-store-answers-the-same, a-long-list-is-answered-whole
- **MACHINEKEYS-002**: A key that was given up stays so after a restart. Every gateway on the same store sees it as soon as giving it up was answered.
  Required scenarios: a-key-stays-given-up-after-a-restart, everyone-on-the-store-sees-it-at-once
- **MACHINEKEYS-003**: When the store can't answer, or a newer gateway took over, every answer is `Records`, never a shorter list. A gateway that was already replaced when it asks makes and deletes nothing. One that is replaced while the cloud makes its machine gets `Records` and must not call that "nothing happened".
  Required scenarios: a-deposed-gateway-gives-nothing-up, a-deposed-gateway-gets-no-machine, a-gateway-deposed-while-it-asks-is-not-told-nothing-happened, a-store-that-cannot-answer-never-answers-less
- **MACHINEKEYS-004**: A machine that is made after its key was given up is listed as given up, refused for use, and can be removed, also after a restart.
  Required scenarios: a-machine-that-arrives-after-its-key-was-given-up-is-found-out

## Who owns what

| Fact | Owner |
|---|---|
| Whether a key was given up | `nessa-machine-keys`, one table: SQLite on one computer, Postgres for a team |
| When a key is given up, and what that means for its machine | the SDK's `CloudMachines`, the only caller of the store |
| Why it was given up, and whether a person asked | the [Cloud Box](cloud-box-machines.md), or the team's machines |

One store serves every use of the same cloud accounts. Cloud Box opens it on
the computer's own file and a team's gateway on the shared database. An entry is
a key and nothing else, and stays for good. That is at most 128 bytes for each
machine ever removed.

There is no state machine of its own here. The rules of keys are modelled in the
[SDK's machine key](https://github.com/nessalabs/workspace-sdk/blob/main/docs/state/machine-key.md),
and what a box does with them in [the machine of a Cloud Box](../../../docs/state/services/gateway/cloud-box-machine.md).

## Verification

- `crates/nessa-machine-keys/tests/retired.rs` runs the same checks on memory,
  SQLite and Postgres (where `NESSA_POSTGRES_URL` names one).
