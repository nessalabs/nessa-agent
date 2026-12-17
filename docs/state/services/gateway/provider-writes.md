---
id: gateway-provider-writes
title: Send a comment to a provider
kind: statechart
status: proposed
parent: gateway
summary: A comment is journaled before it is sent, sent once, and a lost reply
  or a restart leaves it "unknown" and never resends it. Cedar is checked at
  dispatch, and "applied" is only said after the provider answered.
sources:
  - docs/state/tla/services/gateway/ProviderWrites.tla
  - crates/nessa-github-provider/src/domain/intent.rs
  - crates/nessa-github-provider/src/application/provider.rs
  - crates/nessa-github-provider/src/infrastructure/intent_files.rs
  - crates/nessa-gateway/src/providers/writes.rs
  - crates/nessa-issues/src/infrastructure/provider_writes.rs
  - crates/nessa-issues/src/application/provider_writes.rs
diagramLinks: {}
model:
  spec: tla/services/gateway/ProviderWrites.tla
  config: tla/services/gateway/ProviderWrites.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T09:23:34.717Z
  config: tla/services/gateway/ProviderWrites.cfg
  modelDigest: 1966dc683cfe1eedafa81b65fd559b4018717e13dae9b8bd5070655e2ddf1080
  states: 169
  held:
    - CommentPostedAtMostOnce
    - AppliedIsTrue
    - DeniedSentNothing
  broke: []
  unchecked: []
---
# Send a comment to a provider

After the GitHub switch (#2283) the only provider writes are comments and
reactions (Saurav, 2026-12-17). A status, label, title or assignee edit needs a
conditional write that GitHub does not offer, so none is sent.

## A comment

```mermaid
stateDiagram-v2
    [*] --> Intended: receipt journaled
    Intended --> Denied: Cedar refuses at dispatch
    Intended --> Dispatched: Cedar permits, sent once
    Dispatched --> Applied: provider answered
    Dispatched --> Unknown: reply lost or restart
    Applied --> [*]
    Denied --> [*]
    Unknown --> [*]
```

| Fact | Owner |
| --- | --- |
| Whether a comment was sent, and its outcome | the receipt journal, written before dispatch |
| Whether the comment exists upstream | the provider; the next read of the issue shows it |

A person who sees "unknown" can check the issue and send again, which is a new
intent. Nessa never resends a comment by itself.

### On the provider's side

The contract asks a provider to treat a repeated intent as the same action.
GitHub has no idempotency key for a new comment, so the GitHub provider keeps
its own record of intents in its data directory, written and flushed before
it posts:

| Record | A call with that intent |
| --- | --- |
| none | written as sending, then posted; the record becomes posted with the comment's id |
| sending | answered `uncertain`, never posted: the earlier post may have landed |
| posted | answered with the same comment id |

A provider that crashes mid-post keeps the sending record, so a repeat is
uncertain rather than a second comment. The record is the provider's own and
can be lost with its data directory, which is why the gateway's rule above
(never resend) still stands on its own.

| Fact | Owner |
| --- | --- |
| Whether this provider already posted for an intent | the provider's intent record, written before the post |

Reactions have their own page: [set a reaction](provider-reactions.md).

## Model coverage

The [model](../../tla/services/gateway/ProviderWrites.tla) checks that a
comment posts at most once across lost replies, restarts, a call that
arrives twice, a provider crash mid-post and a provider that forgets its
record (`CommentPostedAtMostOnce`), that a denied comment sent nothing, and
that "applied" is true upstream. The controls resend after a lost reply or a
restart, and post for an intent the provider has already seen.

## As built

`Probe::write` (crates/nessa-gateway/src/providers/writes.rs) takes the
intent from the caller, one per person's action, and the writer from the
session. Inside the provider slot it checks the request against the
contract's `provider_comment.input` or `provider_react.input` schema and the
64 KiB UTF-8 byte limit, checks that the mirror's link is shared in the named
scope, that the scope opened with the needed capability, and that
`provider_visible` answers shareable for the shown version. It then asks the
caller's decision (permitted, and what decided it: for a slot page, the
Cedar actions that admitted the call, or `refused:<code>` naming the refusal,
such as `refused:issue_slot_closed` for a page that closed while the call
waited), journals the receipt in `provider_writes` (state `sent`, or `denied`
with nothing sent) with that. It then asks the caller's decision once more,
since the journal write awaited, and only if it still permits does it call the
tool; otherwise the receipt settles failed `withdrawn` and nothing is sent.
This only narrows the model's admission step, which takes the decision and
the send as one. After the exchange it
settles the receipt with the gateway clock: applied, failed with the
provider's code, or unknown. A lost reply, an `uncertain` answer, a malformed
answer (including a tool error without a valid failure), the exchange timing
out, or the journal write being cut off settles unknown. A settle touches only
its own receipt (intent, run and send time), so an attempt that never reached
the journal, such as a retry left waiting on the provider slot, changes
nothing. The same intent again reads its receipt and is never sent twice.
From the moment it journals, the write job holds a guard for its receipt: if
the caller drops the write before it settles (it gave up while the provider
held the call), dropping the job settles that receipt unknown on its own, so
a reaction's target is never left blocked until a restart. The guard stays
the receipt's owner until the store confirms a settle: if saving the settle
fails, it keeps the provider's answer (applied, failed or unknown) and saves
it after the job ends, retrying with backoff.
Each receipt carries the gateway process's run id; a receipt still `sent`
under another run reads as unknown and is marked so by the next write.
