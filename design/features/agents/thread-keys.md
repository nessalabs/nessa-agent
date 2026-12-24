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
  Required scenarios: a-thread-without-a-key-makes-nothing, a-message-after-the-key-was-removed-is-refused-and-its-files-are-home, an-agent-that-takes-no-key-is-refused
- **THREADKEY-002** [model]: The key is read when a message starts and lent before the message is sent, so a key that was changed counts from the next message on: an agent there that rests is started again on it. When that Nessa or its machine stops, the key is gone from there, and the next message lends it again.
  Model rules: gateway-thread-key#ThePickedKeyRuns, gateway-thread-key#GoneWithTheMachine
  Required scenarios: each-message-is-lent-the-key-that-is-saved-now, a-lent-key-is-kept-in-memory-only
- **THREADKEY-003**: Whether a thread may use a key is Cedar's decision, asked for each message. It may when the machine was made for the thread and the thread's person is the one who saved the key. A machine that a person made signs in by itself and is never given one.
  Required scenarios: every-policy-counts, a-machine-of-a-person-is-lent-nothing, another-persons-thread-is-lent-nothing
- **THREADKEY-004**: A key is kept in the vault and nowhere else. No answer, record, log or error of Nessa holds it, and Nessa writes it into no file there or here. Where the agent there says it, the thread shows stars instead, also when the words arrive in pieces. What the agent there says stays, as said, in that machine's own record until the machine is deleted.
  Required scenarios: the-key-is-only-in-the-vault, a-key-that-is-said-there-is-hidden, a-key-that-arrives-in-pieces-is-hidden
- **THREADKEY-005**: Saving, removing and lending a key is recorded with the agent, the thread and machine where there is one, and who began it, also when it is refused or fails, and never with the key. Nothing is saved, removed or lent when it can't be recorded.
  Required scenarios: every-change-and-use-is-on-record, nothing-happens-without-a-record
- **THREADKEY-006**: Only a person who manages this computer's machines sees, saves or removes a key. A locked vault is said as such. Settings shows for each agent only whether a key is saved.
  Required scenarios: only-who-manages-machines-touches-keys, odd-keys-are-refused, a-locked-vault-is-said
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
    N->>V: Read the key
    N->>N: Cedar: may this thread use it?
    N->>M: Files, then the key
    Note over M: In memory only
    N->>M: The message
    M-->>N: The reply, with the key hidden
```

Where a sign-in comes from is one question behind one interface, `SignIns` in
`nessa-away`. It answers "the machine has its own" or "lend it this". A machine
that was prepared with a sign-in can answer the first later on.

## Who owns what

| Fact | Owner |
|---|---|
| The key | the vault, one entry per agent, with who saved it |
| Whether a thread may use it | Cedar, `away_keys/infrastructure/cedar` in `nessa-gateway-machines` |
| Which agents take a key, and in which variable | the agent's facts in `nessa-types` |
| Whether a machine was made for the thread | the thread's away record |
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
- A command that the agent there left running keeps it on the key it started
  with until that command ends.
- When a cloud keeps a resting machine's memory, the key rests with it until the
  machine is woken or deleted.

## Verification

- `spec_threadkey_<number>_<scenario>` in `nessa-away`, `nessa-gateway-machines`
  and `nessa-gateway`.
- Evaluation story `thread-key` with the stand-in cloud.
- State and model: [the key of a thread's machine](../../../docs/state/services/gateway/thread-key.md),
  with controls in `scripts/state-docs/probes/thread-key.mjs`.
