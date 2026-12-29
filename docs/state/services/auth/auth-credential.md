---
id: auth-credential
title: Credential lifecycle and access
kind: statechart
status: implemented
sourceRevision: "d883b0ed6544c112f441ae1de73f443c7306280f"
summary: "A credential is a way to prove who is asking for access."
parent: auth
sources:
  - crates/nessa-auth/src/domain/models.rs
  - crates/nessa-auth/src/domain/transition.rs
  - crates/nessa-auth/src/application/session.rs
  - crates/nessa-auth/src/application/ports.rs
  - crates/nessa-auth/src/application/origin.rs
  - crates/nessa-auth/src/application/revocation.rs
  - crates/nessa-auth/src/application/credential_journal.rs
  - crates/nessa-auth-adapters/tests/revocation.rs
  - crates/nessa-auth/src/application/credential_registry.rs
  - crates/nessa-auth-adapters/src/local/registry.rs
  - crates/nessa-auth-adapters/src/local/registry/surfaces.rs
diagramLinks: {}
diagramDetails:
  - diagram: 0
    node: Unrevoked
    section: Unrevoked credential
  - diagram: 0
    node: Revoked
    section: Revoked credential
  - diagram: 0
    edge:
      {
        from: Unrevoked,
        to: Revoked,
        label: 'explicit revoke [time >= issuance] / keep first revocation'
      }
    section: Explicit revocation
  - diagram: 0
    edge:
      {
        from: Unrevoked,
        to: Revoked,
        label: 'supersede / clamp time and name replacement'
      }
    section: Supersession
  - diagram: 0
    edge:
      {
        from: Revoked,
        to: Revoked,
        label: 'repeated revoke / return no new transition'
      }
    section: Repeated revocation
model:
  spec: tla/services/auth/CredentialReceipt.tla
  config: tla/services/auth/CredentialReceipt.cfg
modelCheck:
  sourceRevision: "d883b0ed6544c112f441ae1de73f443c7306280f"
  checker: tlc-1.7.4
  date: 2026-11-03T03:27:40.688Z
  config: tla/services/auth/CredentialReceipt.cfg
  modelDigest: 2a74e85eaaa99c6e9d6313a680f8a33ecc10c41cd5d40837ce3a4fb9aeb30b1a
  states: 5
  held:
    - TypeOK
    - BearerReturnedOnce
    - ReceiptRequiresOriginal
    - RevocationHasOriginalFact
  broke: []
  unchecked: []
---
# Credential lifecycle and access

A credential is a way to prove who is asking for access. This chart shows whether its record has been revoked; that means that access has been withdrawn.

A credential that has not been revoked can still be expired or lack permission for an action. Those checks happen separately. This chart describes the credential record; it does not describe a connection or the delivery of a secret.

```mermaid
stateDiagram-v2
    [*] --> Unrevoked: issue / record issuance
    Unrevoked --> Revoked: explicit revoke [time >= issuance] / keep first revocation
    Unrevoked --> Revoked: supersede / clamp time and name replacement
    Revoked --> Revoked: repeated revoke / return no new transition
```

## Unrevoked credential

The credential has not been revoked. Its record says who it belongs to, which organization and server it is for, and when it can be used.

“Unrevoked” does not mean it is usable right now. It cannot be used before its creation time or at or after its expiry time. Nessa also checks the person's membership and the permission needed for each action.


## Revoked credential

The credential's access has been withdrawn. Once that revocation is recorded, the credential fails the lifetime check, even if the clock reads an earlier time.

The first accepted revocation time is kept. Revoking does not change who owns the credential, its creation or expiry time, or its listed permissions. The revocation time is a record of the change, not a scheduled future switch.


## Explicit revocation

Revoking a credential means withdrawing its access. The requested time must be when the credential was created or later, even if it has already expired. An earlier time is rejected, and the record stays unchanged.

The first accepted request marks the credential as revoked and prepares a record of who requested the change and when. That record still has to be saved by the calling code. The rule `[time >= issuance]` on the arrow means “the requested time is no earlier than creation.”

```mermaid
sequenceDiagram
    actor Caller
    participant Credential
    Caller->>Credential: Withdraw access at the requested time
    alt Earlier than creation and not already revoked
        Credential-->>Caller: Refuse and keep metadata unchanged
    else At creation or later and not already revoked
        Credential-->>Caller: Return the revocation change record
        Note over Caller: Caller owns saving the change
    else Already revoked
        Credential-->>Caller: Keep the first revocation, with no new change
    end
```

## Supersession

A new credential can replace an old one. This withdraws access from the old credential and records which new credential replaced it.

If the replacement request carries a time earlier than the old credential's creation, Nessa records the revocation at the creation time instead. It still keeps the original request time in the change evidence. An already revoked credential keeps its first revocation.

```mermaid
sequenceDiagram
    participant Caller
    participant Old as Existing credential
    Caller->>Old: Replace with another credential
    alt Not already revoked
        Old->>Old: Use creation time if requested time is earlier
        Old-->>Caller: Change record naming the replacement
        Note over Caller: Requested time and recorded time remain distinguishable
    else Already revoked
        Old-->>Caller: Keep the first revocation
    end
```

## New permissions

A newer Nessa can have permissions that an older one did not. When a gateway that sets itself up starts, it adds them to the credentials Nessa made for this computer: the owner's, the desktop window's, `nessa mcp`'s and those of browsers signed in as the window. The credential stays the same one, with the same secret, times and owner, and the chart above does not change. The registry records each addition in its own list. A credential whose permissions a person chose keeps them. One restricted before the registry noted such a choice can get everything once, which the rule describes. The rule is [AUTHZ-010](../../../../design/features/enterprise/access-policy.md#a-permission-that-is-new).

## Repeated revocation

Revoking the same credential again leaves the first revocation intact. It does not change the time or create another change record, even if the later request supplies an earlier time. Replacing an already revoked credential behaves the same way.

A reply to a repeated command can still include the original saved evidence. That is different from making the change again. Similarly, retrying credential creation does not reveal its secret a second time.


## Current access and storage refusal

Nessa checks access again when a session is authenticated, resumed or used. A successful sign-in does not guarantee that a credential or membership will stay valid for later actions.

Nessa can also refuse to open an unsafe or damaged credential store while preserving the file or lock. That is a storage problem; it does not mean a credential was revoked.


## Original revocation in a held read

Current access reads return the original issuance and an optional original
revocation with credential metadata, membership and one committed revision.
The existing admission hold keeps mutations fenced while its consumer acts.
A credential that has expired but has not been revoked has no revocation fact;
reading expiry does not invent an actor or a revocation command.

For revoked metadata, the local registry reads its actual retained transition
inside that same published snapshot. The immutable fact retains its original
sequence, revision, command correlation, explicit or superseded cause, actor and
requested time. Offline owner recovery keeps LocalOperator. Surface replacement
keeps the principal that actually provisioned it. A later command receipt does
not establish who performed an earlier revocation.

The consuming snapshot checks the fact against current credential identity,
issuance, expiry and recorded revocation, and against original issuance ordering.
Missing required evidence returns Unavailable; contradictory binding or ordering
returns IdentityMismatch. Neither result authorizes a lifecycle effect. The
existing domain transition remains the owner of valid before/after and cause
shapes. Journal identity decoding is shared with original issuance, without a
second history store or permission table. Cedar remains the permission owner.

A malformed stored history refuses cold open without replacing registry bytes.
Repair requires restoring valid original evidence; the reader does not synthesize
it. Ordinary credential issuance still returns its bearer once and reports it
unavailable on replay. The new fact contains no bearer. These relationships are
exercised by [actual-registry and substitution tests](../../../../crates/nessa-auth-adapters/tests/revocation.rs).

This source review traced credential domain transitions, lifetime checks,
current-session refusal, local registry reads and the immutable fact decoder.
Linux checks cover auth, server webhook consumers and private mutation controls.
Runtime webhook revocation/expiry coordination, actual recipient E2E and platform
CI remain separate unfinished work. The first expiry observation belongs to the
[outbox lifecycle](../gateway/webhook-outbox.md), rather than the auth journal.

## Further reading

[Source](../../../../crates/nessa-auth/src/domain/models.rs) · [Related source](../../../../crates/nessa-auth/src/domain/transition.rs)

## Model coverage

Direct model: One issuance command receipt, bearer returned once, first revocation retained and replay returning current metadata without issuing again.

The finite model checks safety only. Requested-time clamping, immutable fact decoder identity/order, audit durability, supersession identity and credential/member policy are documented source contracts, not checked here. Terminal states may stutter; no eventual completion or implementation proof is claimed.

This is a scoped source review at `77a6b620af4d94b234294f6d273fd74b3dfb44c7`. It adds the stated abstraction and does not refresh all earlier narrative claims. Existing page checkpoints are retained where present; reading regression sources is not a test run.
