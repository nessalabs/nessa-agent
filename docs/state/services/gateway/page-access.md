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
  - crates/nessa-publish/src/domain/record.rs
sourceRevision: "3250827e9186a84bd699353200508a38a06aa1d2"
diagramLinks: {}
model:
  spec: tla/services/gateway/PageAccess.tla
  config: tla/services/gateway/PageAccess.cfg
modelCheck:
  sourceRevision: "3250827e9186a84bd699353200508a38a06aa1d2"
  checker: tlc-1.7.4
  date: 2026-12-22T13:10:50.115Z
  config: tla/services/gateway/PageAccess.cfg
  modelDigest: 8668cb50bb84abb5353be6c0d49845099030ca2e3d2962feabf906b380d0e51b
  states: 839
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
- **Only someone who can read the artifact may ask to open its page.** Anyone
  else is refused before the request is saved, so `Moving` never starts.
- **Disagreement sends nothing.** Publishing answers `access_changed`.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `OpenOnlyByChoice` | Files never leave open when the last choice made here was private. |

Uploading and page names are left out. The negative controls are in
[page-publish.mjs](../../../../scripts/state-docs/probes/page-publish.mjs).
