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
  enterprise fresh. Which key it pins is the key rotation page's. Once the view
  is too old it ends visitor sessions and refuses cross-org work, but keeps
  serving its own members. It never treats something a view it applied removed
  as present again."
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
      sibling org."
    Refresh: "The enterprise signs its current revision again with a newer
      issued-at. An enterprise that is offline never does, so the view ages."
    DeliverView: "A view reaches the gateway: a new one, a replay, or a forgery. The
      gateway applies it only if it is newer (a higher revision, or the same
      revision with a newer issued-at) and signed by the pinned key."
    AdmitOwn: "The gateway decides whether its own member may start a session."
    AdmitCross: "The gateway decides whether a visitor from the sibling org may
      start a session."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-17T10:14:58.669Z
  config: tla/services/enterprise/EnterpriseView.cfg
  modelDigest: 551c0a2c2a12898deb5189e8c906b7c5b557535eeffc8b7d8ed946b3c25d05e0
  states: 592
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

1. The pinned enterprise key signed it. How the gateway pins a new key is
   [Rotate the key the enterprise authority signs views with](authority-key-rotation.md);
   this model keeps one key.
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

Joining another enterprise drops the held view before the new enterprise's
first view arrives. In between there is no view, so cross-org work and new
sign-ins are refused, but the running gateway keeps its own members at the
standing the dropped view gave them. The first view of the new enterprise
then decides alone. The model below holds one enterprise and does not cover
this.

## Rules

- `ViewNeverGoesBack`: the revision the gateway holds never goes down.
- `OnlyPinnedKeyAccepted`: a view is applied only if the pinned enterprise
  key signed it.
- `CrossOrgNeedsFreshView`: no visitor is admitted while the held view is past
  its maximum age.
- `OldViewEndsVisitors`: no visitor session is live while the held view is
  past its maximum age. The gateway ends them as the view passes it.
- `QuietEnterpriseStaysFresh`: whenever the held view is past its maximum
  age, an online enterprise can make it fresh again in one step: it can sign
  its newest revision now (or already has), and the gateway applies that
  signature. This holds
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
  issued-at. A view signed by any other key is dropped too.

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

## Bounded rule model

One gateway, one sibling organization, one own member. Revisions 0 to 2:
revision 1 removes the sibling. The forger has its own key and sends a view
at the top revision, dated as late as possible, that brings the sibling
back. Time runs
from 0 to 2 and a view is Old two ticks after it was signed. Of the
signatures of one revision only the newest is kept on the network: an older
one is always dropped, so it adds nothing. Going offline is the enterprise
not signing again. The model does not cover person records or visitor
statements (the visitor session model covers them). Key compromise is out
of scope; the pinned key, rotations, racing replicas and an organization
that falls behind the kept rotations are
[Rotate the key the enterprise authority signs views with](authority-key-rotation.md).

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
| A visitor is admitted on a view past its maximum age | `CrossOrgNeedsFreshView` |
| An own member is refused only because the view is old | `OwnMembersNotCutByAge` |
| A visitor session outlives the view that removed its org | `RemovalAppliedSticks` |
| A visitor session outlives the view's maximum age | `OldViewEndsVisitors` |
| A newer signature of the held revision is dropped, so a stale view cannot be made fresh | `QuietEnterpriseStaysFresh` |
| Witness: the gateway applies a removal | `Witness` |
| Witness: the held view ages past its maximum | `Witness` |
| Witness: a newer signature of the same revision is applied and refreshes the view | `Witness` |
| Witness: a view signed by another key is refused | `Witness` |
| Witness: a replayed older view is dropped | `Witness` |
| Witness: an own member is admitted on a view past its age | `Witness` |
| Witness: a visitor session ends because the view grew old | `Witness` |
