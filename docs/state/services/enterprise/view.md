---
id: enterprise-view
title: "Keep an organization's copy of enterprise facts current"
kind: statechart
status: proposed
sourceRevision: "b7d2f5f0e749a653dcdceb51a1fedb1058e06b06"
parent: enterprise
summary: "An organization's gateway holds a signed view of enterprise facts. It
  applies only a newer view signed by its pinned enterprise key: a higher
  revision, or the same revision with a newer issued-at, which keeps a quiet
  enterprise fresh. It follows a key rotation only when the old key signed it.
  Once the view is too old it ends visitor sessions and refuses cross-org work,
  but keeps serving its own members. It never treats something a view it applied
  removed as present again."
sources:
  - docs/state/tla/services/enterprise/EnterpriseView.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-membership.md
  - crates/nessa-gateway/src/enterprise/application.rs
diagramLinks: {}
model:
  spec: tla/services/enterprise/EnterpriseView.tla
  config: tla/services/enterprise/EnterpriseView.cfg
  steps:
    Tick: "Time passes; the held view ages from the time it was signed. When it
      passes its maximum age, the gateway ends every visitor session in the same
      step."
    Publish: "The enterprise publishes its next revision. One revision removes the
      sibling org; a later one comes with a key rotation signed by the old key."
    Refresh: "The enterprise signs its current revision again with a newer
      issued-at. An enterprise that is offline never does, so the view ages."
    DeliverView: "A view reaches the gateway: a new one, a replay, or a forgery. The
      gateway applies it only if it is newer (a higher revision, or the same
      revision with a newer issued-at) and signed by the pinned key."
    DeliverRot: "A key rotation reaches the gateway. It is taken only if the pinned
      key signed it."
    AdmitOwn: "The gateway decides whether its own member may start a session."
    AdmitCross: "The gateway decides whether a visitor from the sibling org may
      start a session."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-07T01:43:13.823Z
  config: tla/services/enterprise/EnterpriseView.cfg
  modelDigest: a6a2d410401d2b5dd532c46893637aaaa078aaa895c87f063735c0de31040e1f
  states: 1280
  held:
    - TypeOK
    - ViewNeverGoesBack
    - OnlyPinnedKeyAccepted
    - CrossOrgNeedsFreshView
    - OwnMembersNotCutByAge
    - RemovalAppliedSticks
    - OldViewEndsVisitors
    - QuietEnterpriseStaysFresh
    - Witness
  broke: []
  unchecked: []
---
# Keep an organization's copy of enterprise facts current

Each organization's gateway keeps a signed copy of the enterprise's facts,
its view. The enterprise's store is the authority. The view is a cache,
ordered by the enterprise's revision. The gateway makes every decision
against the view it holds: whether its own member may work, and whether a
visitor from a sibling organization may.

```mermaid
stateDiagram-v2
 [*] --> Fresh: the first view is applied
 Fresh --> Fresh: a newer view, or a new signature of the held revision
 Fresh --> Old: the view passes its maximum age, and visitor sessions end
 Old --> Fresh: a newer view, or a new signature of the held revision
 Old --> Old: a replay, an older view or a forgery is dropped
```

A delivery may be new, late, repeated or forged. The gateway applies a view
only if both hold:

1. The pinned enterprise key signed it. The gateway pins a new key only from a
   rotation statement that the key pinned before signed.
2. It is newer than the held view: a higher revision, or the same revision
   with a newer issued-at. An older revision is dropped, whatever it says.

The enterprise signs the same revision again from time to time, with a newer
issued-at. The gateway applies it: the facts do not change, only the age
does. So an enterprise with nothing to change still keeps every
organization's view fresh.

A view has a maximum age, counted from its issued-at. Once the view is Old
the gateway ends every live visitor session at once, and refuses all new
cross-org work (visitor sessions, directory search, new cross-org shares).
It keeps serving its own members: age alone never refuses them. When the
gateway applies a view that removes something (a sibling organization, a
person), it ends that thing's sessions at once and refuses it from then on.

## Rules

- `ViewNeverGoesBack`: the revision the gateway holds never goes down.
- `OnlyPinnedKeyAccepted`: a view is applied only if the pinned enterprise
  key signed it, or a key that the enterprise rotated to with a statement
  signed by the key pinned before.
- `CrossOrgNeedsFreshView`: no visitor is admitted while the held view is past
  its maximum age.
- `OldViewEndsVisitors`: no visitor session is live while the held view is
  past its maximum age. The gateway ends them as the view passes it.
- `QuietEnterpriseStaysFresh`: whenever the held view is past its maximum
  age, an online enterprise can make it fresh again in one step: it can sign
  its newest revision now (or already has), and the gateway applies that
  signature, at most after taking the key rotation sent with it. This holds
  even when nothing has changed. The model checks it with `ENABLED`: the
  enterprise's re-signing step is enabled, and the gateway's apply check
  passes for the signature it would make.
- `OwnMembersNotCutByAge`: the gateway records why it refuses its own member,
  and the cause is never the view's age.
- `RemovalAppliedSticks`: once the gateway applied a view in which something
  is gone, it holds that thing gone and serves no session for it again.

## Who owns what

- The enterprise owns the facts, their revision, and its signing key.
- The gateway owns the view it holds, the pinned key and its sessions.
- What is dropped as stale: any view with a lower revision than the held one,
  by revision, and any signature of the held revision that is not newer, by
  issued-at. A view or rotation signed by any other key is dropped too.

## What the model shows

- **Same revision, newer issued-at, must be accepted.** Without it a quiet
  enterprise, with nothing to change, would let every organization's view
  grow old and cut all cross-org work.
- **Refusing new visitors on an old view is not enough.** A visitor admitted
  while the view was fresh keeps working unless the gateway ends the session
  as the view passes its maximum age.
- **Ending sessions belongs to applying the view.** Refusing new sessions is
  not enough: a visitor admitted before the removal keeps working unless the
  gateway ends the session when it applies the revision.
- **A forged rotation is as bad as a forged view.** If the gateway took a
  rotation that the pinned key did not sign, every later forgery would pass
  the key check.

## Bounded rule model

One gateway, one sibling organization, one own member. Revisions 0 to 2:
revision 1 removes the sibling, revision 2 rotates the key. The forger has
its own key and sends a view at the top revision, dated as late as possible,
that brings the sibling back, and a rotation that pins its own key. Time runs
from 0 to 2 and a view is Old two ticks after it was signed. Of the
signatures of one revision only the newest is kept on the network: an older
one is always dropped, so it adds nothing. Going offline is the enterprise
not signing again. The model does not cover person records or visitor
statements (the visitor session model covers them). Key compromise and
rotation races are out of scope.

## Model coverage

Disposition: direct model. The bounded rule model section names the modeled
owner slice and finite abstraction.

Excluded: all exclusions stated in the Bounded rule model section remain
outside verification.

## Negative controls and witnesses

| Probe | Expected to break |
| --- | --- |
| A replayed older revision replaces the held view | `ViewNeverGoesBack` |
| A view signed by the forger's key is applied | `OnlyPinnedKeyAccepted` |
| A rotation signed by the forger's key pins the forger's key | `OnlyPinnedKeyAccepted` |
| A visitor is admitted on a view past its maximum age | `CrossOrgNeedsFreshView` |
| An own member is refused only because the view is old | `OwnMembersNotCutByAge` |
| A visitor session outlives the view that removed its org | `RemovalAppliedSticks` |
| A visitor session outlives the view's maximum age | `OldViewEndsVisitors` |
| A newer signature of the held revision is dropped, so a stale view cannot be made fresh | `QuietEnterpriseStaysFresh` |
| Witness: the gateway takes the enterprise's key rotation | `Witness` |
| Witness: a view signed with the rotated key is applied | `Witness` |
| Witness: the gateway applies a removal | `Witness` |
| Witness: the held view ages past its maximum | `Witness` |
| Witness: a newer signature of the same revision is applied and refreshes the view | `Witness` |
| Witness: a view signed by another key is refused | `Witness` |
| Witness: a replayed older view is dropped | `Witness` |
| Witness: a rotation not signed by the pinned key is refused | `Witness` |
| Witness: an own member is admitted on a view past its age | `Witness` |
| Witness: a visitor session ends because the view grew old | `Witness` |
| Witness: the view is past its age while the gateway has not yet taken the rotation | `Witness` |
