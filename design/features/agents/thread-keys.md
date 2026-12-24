# The sign-in of a thread's own machine

## User intent

> "So yeah, let's get this completed"

(Saurav, 2026-12-24. That a new machine signs in with a key the person picks was
decided for them while they were away. The first part is
[threads on other machines](away-threads.md).)

A machine that Nessa makes for a thread is empty: its agent isn't signed in. The
person picks a key for that in Settings. Until they do, nothing runs there, and
Nessa says what to do. It never takes their usual sign-in along.

## Requirements

- **THREADKEY-001** [model]: Without a key for its agent, a thread on a machine of its own is refused before anything is made, moved or sent, and so is each later message. The refusal says that the key is added in Settings under Accounts. Nessa never picks a key, falls back to another one, or copies a sign-in of this computer.
  Model rules: gateway-thread-key#NothingWithoutAKey
  Required scenarios: a-thread-without-a-key-makes-nothing, a-message-after-the-key-was-removed-is-refused-and-its-files-are-home, an-agent-that-takes-no-key-is-refused, each-refusal-says-what-to-do
- **THREADKEY-002** [model]: The key is read and lent right before a message is sent, so a key that was changed counts from the next message on. That message runs in a new session there, with an agent of its own, so nothing that started on the key before answers it. An earlier message that still runs there, on any key, is stopped before the next one is sent, so only one is ever at work on the files. A message that the person stops while it waits for that is never sent. The agent is told that the earlier messages are gone and the files are not. When that Nessa or its machine stops, the key is gone from there, and the next message lends it again.
  Model rules: gateway-thread-key#ThePickedKeyRuns, gateway-thread-key#OneAtWork, gateway-thread-key#GoneWithTheMachine
  Required scenarios: each-message-is-lent-the-key-that-is-saved-now, a-changed-key-gets-a-session-of-its-own, a-message-that-still-runs-on-the-key-before-is-stopped-first, no-message-is-sent-beside-an-earlier-one, a-message-stopped-before-it-was-sent-is-never-sent, a-session-that-goes-while-it-is-stopped-is-settled, a-lent-key-is-kept-in-memory-only
- **THREADKEY-003**: Whether a thread may use a key is Cedar's decision, asked for each message. It may when the machine was made for the thread and the thread's person is the one who saved the key. For a machine that a person made no key is asked for: it signs in by itself. Only a Nessa that was set up on a machine made for a thread takes a key, so no other one can be made to run on it.
  Required scenarios: every-policy-counts, a-machine-of-a-person-is-lent-nothing, a-machine-of-a-person-is-never-lent-the-saved-key, another-persons-thread-is-lent-nothing, only-a-machine-of-a-thread-is-told-that-it-is-one, only-a-machine-of-a-thread-says-that-it-is-one, only-a-machine-of-a-thread-can-be-lent-a-key
- **THREADKEY-004**: A key is kept in the vault and nowhere else. No answer, record, log or error of Nessa holds it, and Nessa writes it into no file there or here. Where the agent or an error there says it, or 16 letters of it in a row, the thread shows stars instead, also when the words arrive in pieces or were cut short. What the agent there says stays, as said, in that machine's own record until the machine is deleted.
  Required scenarios: the-key-is-only-in-the-vault, a-key-that-is-said-there-is-hidden, a-key-that-arrives-in-pieces-is-hidden
- **THREADKEY-005**: Saving, removing and lending a key is recorded before it happens and as it ended, also when it is refused or fails, and never with the key. A change names who asked for it, and whose key was there before. A loan names the thread, whose thread it is, the machine that was reached, and the Cedar policy that allowed it. Nothing is saved, removed or lent when it can't be recorded.
  Required scenarios: every-change-and-use-is-on-record, a-policy-without-an-answer-lends-nothing-and-is-on-record, a-loan-is-recorded-as-it-ended-with-the-machine-it-reached, nothing-happens-without-a-record
- **THREADKEY-006**: Only a person who manages this computer's machines sees, saves or removes a key. A locked vault is said as such. Settings shows for each agent only whether a key is saved.
  Required scenarios: only-who-manages-machines-touches-keys, odd-keys-are-refused, the-protocol-takes-the-same-keys, a-locked-vault-is-said
- **THREADKEY-007**: An agent on a new machine that isn't signed in there runs on the lent key alone, from Settings to the report.
  Required scenarios: a-key-from-settings-runs-a-thread-elsewhere

## How it goes

```mermaid
sequenceDiagram
    participant P as Person
    participant N as Nessa here
    participant V as Vault
    participant M as Nessa on the thread's machine
    P->>N: Settings: save a key for Claude
    N->>V: Keep it
    Note over N: A message for a thread elsewhere
    N->>N: Is there a key, and may this thread use it?
    N->>M: The files
    N->>V: Read the key
    N->>N: Cedar: may this thread use it?
    N->>N: Record the loan
    N->>M: The key
    Note over M: In memory only
    N->>N: Record how it ended
    N->>M: The message
    M-->>N: The reply, with the key hidden
```

Where a sign-in comes from is one question behind one interface, `SignIns` in
`nessa-away`. It answers "the machine has its own" or "lend it this". A machine
that was prepared with a sign-in can answer the first later on.

## Who owns what

| Fact | Owner |
|---|---|
| The key | the vault, one entry per agent, with who saved it and an id of its own |
| Which key a session there runs on | the thread's away record, by that id |
| Whether a thread may use it | Cedar, `away_keys/infrastructure/cedar` in `nessa-gateway-machines` |
| Which agents take a key, and in which variable | the agent's facts in `nessa-types` |
| Whether a machine was made for the thread | the thread's away record |
| Whether a Nessa runs on a machine of a thread | `NESSA_THREAD_MACHINE`, which the Nessa that made the machine writes there |
| The key while that Nessa runs | that Nessa's memory |

## Plan

- [x] `model` The key's way as states, checked with controls.
- [x] `keys` The vault entries, the policy, the record of what happened.
- [x] `lend` The interface, the lending, the hiding.
- [x] `settings` A row for each agent under Accounts.
- [x] `story` The evaluation story `thread-key`: a made-up key from Settings and an agent that isn't signed in.

Lending is one call per message. Hiding costs O(what an answer holds) per read.

## Left out

- A machine that was prepared with a sign-in.
- Hiding a key that the agent there encodes, or writes into a file of the
  project. The agent runs on the key, so it can read it, as on any computer.
- Agents that take no key: they run on a person's own machine, signed in there.
- Asking the provider whether a key works. The first message tells.
- What an agent there left running, such as a command, keeps the key it started
  with until it ends or the machine rests.
- Two people on one Nessa share the one entry of an agent. The second sees that a
  key is saved, and their threads are told that it is someone else's.
- When a cloud keeps a resting machine's memory, the key rests with it until the
  machine is woken or deleted.

## Verification

- `spec_threadkey_<number>_<scenario>` in `nessa-away`, `nessa-gateway-machines`
  and `nessa-gateway`.
- Evaluation story `thread-key` with the stand-in cloud.
- State and model: [the key of a thread's machine](../../../docs/state/services/gateway/thread-key.md),
  with controls in `scripts/state-docs/probes/thread-key.mjs`.
