---
id: gateway-page-access
title: Choose who can open a page
kind: statechart
status: proposed
parent: gateway
summary: The gateway keeps its own record of who can open a page. An answer only
  says that a move was made once, so the page is read before the record changes.
sources:
  - design/features/gateway/page-publishing.md
  - crates/nessa-publish/src/application/first.rs
  - crates/nessa-publish/src/application/changes.rs
  - crates/nessa-publish/src/application/taking_in.rs
  - crates/nessa-publish/src/domain/record.rs
sourceRevision: "0ffd3a816b02dcbfb97cf021c0d5d4a259a5500c"
diagramLinks: {}
model:
  spec: tla/services/gateway/PageAccess.tla
  config: tla/services/gateway/PageAccess.cfg
modelCheck:
  sourceRevision: "e766a1a8625db5fd5c8d7c8a3293b4cc6e04f713"
  checker: tlc-1.7.4
  date: 2026-12-23T15:17:48.062Z
  config: tla/services/gateway/PageAccess.cfg
  modelDigest: b1c1b8f64feffa61c3e8655408958d0177281eb15bb1a5bf2d08425cd372050f
  states: 1598
  held:
    - OpenOnlyByChoice
  broke: []
  unchecked: []
---
# Choose who can open a page

A page is open to everyone, to anyone with its link, or only to people who were
added. A public page's files leave this computer open. A link page's leave
locked with the key in its link, and a private page's with the key of its room.
The gateway decides which by its own record, so a mistake at the service, or
another computer, can't open what the person here made private.

```mermaid
stateDiagram-v2
    [*] --> Private
    [*] --> Public
    [*] --> Link
    [*] --> Theirs: somebody else's page
    Theirs --> Private: taken in, seen private or it is private
    Theirs --> Public: taken in, seen public and it is public
    Theirs --> Link: taken in, seen link only and it is
    Private --> Moving: setAccess / what it moves to and from which revision is saved
    Public --> Moving: setAccess / the same
    Link --> Moving: setAccess / the same
    Moving --> Private: the page is private at the next revision
    Moving --> Public: the page is public, under the chosen name, at the next revision
    Moving --> Link: the page is link only at the next revision
    Moving --> Unknown: no answer, a restart, or others changed the page since
    Unknown --> Moving: the same request again
    Unknown --> Refused: publish, and the page and the record disagree
    Refused --> Moving: setAccess says here which it should be
```

- **Closing counts at once.** The record says private before the move is sent.
  It stays so when the move failed, until the person says which it should be.
- **A move to the link closes and opens.** What was public counts as private at
  once, and the link counts once it is seen.
- **Opening counts once it is seen.** The page is read, and must be public under
  the chosen name, or link only, at the one revision that move makes. Nessa pages gives an old
  answer again when a request is repeated, so the answer alone is not enough.
- **An old opening is not sent again** once a newer move was asked for. The
  record names the request that chose the access last, so an old first publish
  that is repeated leaves the page as the newer request made it.
- **Asking for what the page already is counts too.** It ends an opening that
  was still pending, so one that arrives late opens nothing.
- **Every change from here settles a pending opening first**, because it moves
  the page past the one revision that proves it.
- **Somebody else's page has no record until it is taken in.** The request says
  how the person sees it, and the page is read. Only when both say public, or
  both say link only, does the record. Taking it in again says it again. Its owner's
  record is never changed this way.
- **Only someone who can read the artifact may ask to open its pages.** Anyone
  else is refused before the request is saved, so `Moving` never starts.
- **Disagreement sends nothing.** Publishing answers `access_changed`.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `OpenOnlyByChoice` | Files never leave for more people than the last choice made here allows: open only when it was public, with the key in the link only when it was not private. |

Uploading and page names are left out. The negative controls are in
[page-publish.mjs](../../../../scripts/state-docs/probes/page-publish.mjs).
