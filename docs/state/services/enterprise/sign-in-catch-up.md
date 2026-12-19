---
id: enterprise-sign-in-catch-up
title: "Sign in while the enterprise's directory follower catches up"
kind: statechart
status: proposed
parent: enterprise
summary: "A new directory follower records, under its fence, that it is catching
  up, and every view carries that mark. While it is set the enterprise answers
  no bind, and the organization admits no window that reached the authority. A
  sign-in whose view already lists the pair refreshes to the enterprise's
  current revision first when the authority is reachable; when it is not, the
  organization admits from the view it holds whatever its mark says, as
  contracts rule 6 requires."
sources:
  - docs/state/tla/services/enterprise/SignInCatchUp.tla
  - docs/design/enterprise-layer/contracts.md
  - design/features/enterprise/enterprise-identity.md
diagramLinks: {}
model:
  spec: tla/services/enterprise/SignInCatchUp.tla
  config: tla/services/enterprise/SignInCatchUp.cfg
  steps:
    Provider: "The provider removes the pair, or adds it back."
    Network: "The organization loses, or regains, its way to the authority."
    Follow: "The follower applies the provider's truth and records it is caught up."
    Takeover: "A new follower takes over and records that it is catching up."
    SignIn: "A window signs in: a refresh when the view lists the pair and the
      authority is reachable, the held view when it is not, a bind otherwise."
    Apply: "The organization applies the current view."
    Admit: "The organization admits from a view at the learned revision or later
      that lists the person Active; one that reached the authority also needs
      the view to say the follower is caught up."
    End: "The session, or a sign-in in progress, ends."
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-19T02:49:01.190Z
  config: tla/services/enterprise/SignInCatchUp.cfg
  modelDigest: 52c698ebf364521d68a1b666a556f0650622182fd6a240f0efcb908eee5c1dfd
  states: 1032
  held:
    - TypeOK
    - NoAdmitBehindProvider
    - NoBindForGonePair
    - NoOutageLockout
    - Witness
  broke: []
  unchecked: []
---
# Sign in while the enterprise's directory follower catches up

A provider can remove someone while the enterprise's directory follower is
down. The follower that takes over has not seen the removal yet, and a view
from before it still lists the person Active. This page is how a sign-in
waits for the follower without locking an organization out during an
outage. Who a view lists is [the sign-in page](identity-lift.md)'s.

## Who owns what

- **The follower**: whether it has caught up since it took over, a field it
  writes in the enterprise record under its fence (it changes the revision).
  With no follower (a token-claim or roster source) it is always caught up.
- **The organization**: the view it holds and the session it admits.

## Sign-in

```mermaid
stateDiagram-v2
    [*] --> Learn
    Learn --> Waiting: view lists the pair and the authority answers a refresh with the current revision
    Learn --> Waiting: view lists the pair and the authority cannot be reached (held view)
    Learn --> Waiting: bind answered (only while the follower is caught up)
    Learn --> Refused: bind while the follower is catching up (busy)
    Waiting --> Admitted: view at that revision or later, person Active, and follower caught up if the authority was reached
```

## Rules

- `NoAdmitBehindProvider`: no sign-in that began after the current follower
  took over, and reached the authority, is admitted before the follower
  applied a removal the provider had made by then. Three residuals are
  stated, not hidden: a sign-in already under way at the takeover is
  ordered before it; a sign-in while the authority cannot be reached is
  admitted from the held view (contracts rules 5 and 6); and before any
  takeover the follower's own polling lag is the feed's.
- `NoBindForGonePair`: the enterprise never makes or answers the person of
  a pair the provider had removed when the current follower took over,
  while that follower has not applied it. The follower takes over without
  knowing whether it is behind, so the guard (no bind while catching up)
  refuses more than the rule needs.
- `NoOutageLockout`: a sign-in that could not reach the authority can
  always be admitted from a held view that lists its person Active.

## What the model shows

- **Refresh when the view lists the pair.** Without it a person removed at
  the provider while the follower was down signs in from the older view.
- **Check the follower in the view.** The enterprise refusing binds is not
  enough: a pair the view lists never asks for a bind.
- **Not during an outage.** Requiring the caught-up mark on the outage path
  locks every listed member out for the whole outage after a takeover.

## Bounded rule model

One sign-in pair, one window that signs in again after its session ends,
the way to the authority toggling at any time (the network for a served
enterprise; for an enterprise of one, in process, the store). The view lists
the pair once bound; whom a served view lists is the sign-in page's.
Revisions stop at 3.

## Negative controls and witnesses

`scripts/state-docs/probes/sign-in-catch-up.mjs`; each control breaks only
its rule, also checked one rule at a time.

| Probe | Expected to break |
| --- | --- |
| Admit a pair the view lists without learning the current revision while the authority is reachable | `NoAdmitBehindProvider` |
| Admit a sign-in that reached the authority while the view says the follower is catching up | `NoAdmitBehindProvider` |
| Answer a bind while the follower is catching up | `NoBindForGonePair` |
| During an outage, require the held view to say the follower has caught up | `NoOutageLockout` |

Witnesses: a window is admitted; a new follower takes over behind the
provider; a window is admitted from the held view during an outage while
the follower is catching up; a window is admitted after the new follower
caught up.
