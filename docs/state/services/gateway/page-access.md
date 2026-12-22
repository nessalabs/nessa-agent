---
id: gateway-page-access
title: Move a page between public and private
kind: statechart
status: proposed
parent: gateway
summary: The gateway keeps its own record of private or public. An answer only
  says that a move was made once, so the page is read before the record changes.
sources:
  - design/features/gateway/page-publishing.md
  - crates/nessa-publish/src/application/first.rs
  - crates/nessa-publish/src/application/changes.rs
  - crates/nessa-publish/src/application/taking_in.rs
  - crates/nessa-publish/src/domain/record.rs
sourceRevision: "a7adc693cfd318ce4150234b897e56931f2ce7ca"
diagramLinks: {}
model:
  spec: tla/services/gateway/PageAccess.tla
  config: tla/services/gateway/PageAccess.cfg
modelCheck:
  sourceRevision: "3250827e9186a84bd699353200508a38a06aa1d2"
  checker: tlc-1.7.4
  date: 2026-12-22T19:49:19.265Z
  config: tla/services/gateway/PageAccess.cfg
  modelDigest: 5cdaf7040d9a32669ae8f8b76922a1e016f6e1efad514fffabae734dc5d44237
  states: 853
  held:
    - OpenOnlyByChoice
  broke: []
  unchecked: []
---
# Move a page between public and private

A public page's files leave this computer open. A private page's leave locked.
The gateway decides which by its own record, so a mistake at the service, or
another computer, can't open what the person here made private.

```mermaid
stateDiagram-v2
    [*] --> Private
    [*] --> Public
    [*] --> Theirs: somebody else's page
    Theirs --> Private: taken in, seen private or it is private
    Theirs --> Public: taken in, seen public and it is public
    Private --> Moving: setAccess / what it moves to and from which revision is saved
    Public --> Moving: setAccess / the same
    Moving --> Private: the page is private at the next revision
    Moving --> Public: the page is public, under the chosen name, at the next revision
    Moving --> Unknown: no answer, a restart, or others changed the page since
    Unknown --> Moving: the same request again
    Unknown --> Refused: publish, and the page and the record disagree
    Refused --> Moving: setAccess says here which it should be
```

- **Closing counts at once.** The record says private before the move is sent.
  It stays so when the move failed, until the person says which it should be.
- **Opening counts once it is seen.** The page is read, and must be public under
  the chosen name at the one revision that move makes. Nessa pages gives an old
  answer again when a request is repeated, so the answer alone is not enough.
- **An old opening is not sent again** once a newer move was asked for. The
  record names the request that chose the access last, so an old first publish
  that is repeated leaves the page as the newer request made it.
- **Asking for what the page already is counts too.** It ends an opening that
  was still pending, so one that arrives late opens nothing.
- **Every change from here settles a pending opening first**, because it moves
  the page past the one revision that proves it.
- **Somebody else's page has no record until it is taken in.** The request says
  whether the person sees it public or private, and the page is read. Only when
  both say public does the record. Taking it in again says it again. Its owner's
  record is never changed this way.
- **Only someone who can read the artifact may ask to open its page.** Anyone
  else is refused before the request is saved, so `Moving` never starts.
- **Disagreement sends nothing.** Publishing answers `access_changed`.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `OpenOnlyByChoice` | Files never leave open when the last choice made here was private. |

Uploading and page names are left out. The negative controls are in
[page-publish.mjs](../../../../scripts/state-docs/probes/page-publish.mjs).
