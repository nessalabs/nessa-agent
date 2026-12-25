---
id: gateway-app-principal-gate
title: Count what an installed app keeps and runs
kind: statechart
status: implemented
parent: gateway
summary: One gate per installed app decides its limits where its work takes
  effect, counting every record it keeps and everything it has at work,
  across a restart.
sourceRevision: "6ea46a19561d983d851c25789af5f97483a8c439"
sources:
  - crates/nessa-conversation/src/application/service/sharing/principals.rs
  - crates/nessa-conversation/src/application/service/sending/resumption.rs
  - crates/nessa-conversation/src/application/service/sending/background_tasks.rs
  - crates/nessa-conversation/src/application/service.rs
  - crates/nessa-conversation/src/application/service/creating/create.rs
  - crates/nessa-conversation/src/application/service/sending/submit.rs
  - crates/nessa-conversation-stores/src/infrastructure/store.rs
  - crates/nessa-conversation/tests/conversation/principals.rs
  - crates/nessa-server/src/composition/app_credentials.rs
  - crates/nessa-auth/src/adapters/cedar/policies.cedar
diagramLinks: {}
model:
  spec: tla/services/gateway/AppPrincipalGate.tla
  config: tla/services/gateway/AppPrincipalGate.cfg
---
# Count what an installed app keeps and runs

An installed app signs in as a principal of its own and can create chats and
send messages in them. The conversation service keeps one gate for each such
app. Every create or new send by the app is decided under that gate, where
the work takes effect, and the gate is the one place that knows what the app
keeps and has at work. How the owner ends that work is
[its own page](app-principal-teardown.md).

## One call by the app

Take an app that keeps one chat and has nothing running, under the default
limits of 10,000 kept and 32 at work. It sends a message to its chat:

1. The service answers a replay of a request that already took effect from
   its receipt, before the gate. A replay is never counted again.
2. The call takes the app's gate. Another call by the same app, on any
   socket, waits here, and so do the owner's calls about this app (its
   activity, stop, revoke and uninstall). Calls by other apps do not.
3. Under the gate the service settles what it holds as busy. A chat leaves
   the busy set only once it has no work left: its agent shows nothing
   unsettled, it carries no unfinished mark, no detached background command
   of its is running or on its way, and it has no ask waiting that auto-pick will answer. For a create it also counts what the app
   keeps: every record of the app's without a tombstone, and every chat
   without one made for it in its own project (the person's, by its
   `madeFor`), whether or not the catalogue lists it yet. The catalogue lists a chat only once its summary
   is written, and a chat nobody wrote in may never be listed.
4. A message to a chat already at work spends nothing, so the fence alone
   decides it. This covers the service's own follow-ups, such as an
   auto-pick's answer or a background command's result, which carry no
   credential of the app's.
5. Anything that spends asks Cedar `appCredential.use` (policy
   `app_use.limits`) with those counts, of the app's current credential. A
   revoked credential, or a fenced app, is refused. Over a limit, the call is
   answered `plugin_limit_reached` and nothing is written.
6. Admitted, a send counts its chat busy at once, before the agent has the
   message, and the call keeps the gate until its record or message has
   landed. Only then can the next call be counted.

```mermaid
stateDiagram-v2
    [*] --> Waiting
    Waiting --> Answered: replay of an effect already taken
    Waiting --> Refused: gate taken / fenced
    Waiting --> Admitted: gate taken / send to a chat at work, nothing spent
    Waiting --> Counting: gate taken / create, or send that starts work
    Counting --> Refused: app_use.limits over a limit, or credential not current
    Counting --> Admitted: app_use.limits allows / send counted busy
    Admitted --> Landed: record or message written / gate let go
    Admitted --> Failed: effect failed / gate let go
    Refused --> [*]
    Answered --> [*]
    Landed --> [*]
    Failed --> [*]
```

A create whose record was written but whose answer was lost counts from its
record, as any other does. A failed send may already have reached the agent;
its chat then simply stays busy until that work settles.

## Work that starts outside the gate

Four kinds of work run for the app without a new call through the gate.
Each is counted by the chat it belongs to, which the gate already holds.

- **A retry after a failure.** A turn that failed in a way a retry can fix
  lets its agent go and stays owed under the chat's unfinished mark. The
  retry later resumes it without asking the gate. The mark keeps the chat
  busy meanwhile.
- **A detached background command.** It keeps running after its turn has
  settled, and its result comes back as a message from the service. The
  running command keeps the chat busy.
- **An ask auto-pick will answer.** The agent asked the owner and its turn
  settled. When nobody answers in time, auto-pick answers with the
  recommended choice, as a message from the service. The waiting ask keeps
  the chat busy, so that answer spends nothing.
- **Resumption after a restart.** A turn the restart cut off is owed under
  its mark, written before the agent was asked, and resumes at start without
  asking the gate.

## What survives a restart

The gate lives in memory. The first call after a start seeds the busy set
from every record of the app's and every chat made for it in its project,
then keeps those with work. The marks are
loaded first, once, by whichever comes first: resumption at start, or that
call. Without that, a chat whose turn the restart cut off would look settled
until resumption opened it, and the app could start more on top of it.

Detached commands do not survive a restart: each is settled as interrupted,
and its result is delivered through the gate as new work, counted and asked
then. An ask auto-pick will answer survives in the chat's summary. The model
keeps all deferred work across the restart, which is the stricter case. The fence is
gone after a restart too. A revoked app is still refused, by its credential,
whenever it would spend.

## Bounded rule model

The model follows one app with three chat ids and two call slots, each
reused once its call ends, at most two kept and one at work. It separates the
records from the gate's busy set, the agents' own work, owed turns and
deferred work (commands and asks auto-pick will answer), and has one restart that cuts off what runs and empties
the gate and the marks in memory. It checks that the app never keeps or runs
more than it may. The catalogue is left out, as if it listed nothing yet:
the gate no longer asks it, and a control that counts from it is caught. The
chats are interchangeable, so TLC checks one of each arrangement.

It abstracts Cedar to the two limits and a credential to always current here.
Revoke, uninstall and the fence are
[the teardown model](app-principal-teardown.md). Channels, steer injection, a
second app, and a stale mark written back by a slow read are excluded. It
checks safety on a finite state space only, not the Rust code and not
eventual completion. The negative controls are in
[gateway-host.mjs](../../../../scripts/state-docs/probes/gateway-host.mjs),
and the review is recorded in the pull request.
