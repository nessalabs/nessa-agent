---
id: gateway-page-publish
title: Publish an artifact as a page
kind: statechart
status: proposed
parent: gateway
summary: A publish saves its one switch before sending it, so a lost answer, a
  restart or a second request never publishes twice or makes a second page.
sources:
  - design/features/gateway/page-publishing.md
  - crates/nessa-gateway-cloud/src/methods/pages/changes.rs
  - crates/nessa-publish/src/application/publishing.rs
  - crates/nessa-publish/src/application/switching.rs
  - crates/nessa-publish/src/application/first.rs
  - crates/nessa-publish/src/application/requests.rs
  - crates/nessa-publish/src/application/keeping_up.rs
  - crates/nessa-gateway-cloud/src/nessa_cloud/publish/following.rs
  - crates/nessa-publish-core/src/publish.rs
  - protocol/product/v1.json
sourceRevision: "f64b206c1d7f8a9284851a777a70e52043acc769"
diagramLinks: {}
model:
  spec: tla/services/gateway/PagePublish.tla
  config: tla/services/gateway/PagePublish.cfg
modelCheck:
  sourceRevision: "3250827e9186a84bd699353200508a38a06aa1d2"
  checker: tlc-1.7.4
  date: 2026-12-22T13:10:43.114Z
  config: tla/services/gateway/PagePublish.cfg
  modelDigest: cf95ba3fb1dbc0cc357478dbef76fdc811b4d7d027aafd8f47149ced3f481d3e
  states: 1829
  held:
    - PublishedOnce
    - OnePage
    - TrueAnswers
    - DecidedOnWhatWasSeen
  broke: []
  unchecked: []
---
# Publish an artifact as a page

The gateway publishes with the person's Nessa Cloud account. Nessa pages owns
the page, its versions and its revision
([releases](https://github.com/nessalabs/nessa-pages/blob/build/nessa-cloud/contract/releases/releases.md)).
The gateway owns two saved facts: which page an artifact has, and the one
switch each request may send.

```mermaid
stateDiagram-v2
    [*] --> Making: first publish / the page's request id is saved
    [*] --> Ready: the artifact has a page
    Making --> Ready: the page exists / its id is saved
    Ready --> Refused: the page moved, or was live before a first publish
    Ready --> Switching: files uploaded / the switch is saved, then sent
    Switching --> Published: the cloud did it
    Switching --> Checking: the page moved
    Checking --> Published: this version went live once
    Checking --> Refused: it never did
    Checking --> Unknown: sent before, and the version is no longer listed
    Making --> Unknown: no answer, or a restart
    Ready --> Unknown: a restart
    Switching --> Unknown: no answer, or a restart
    Unknown --> Making: asked again, page not known
    Unknown --> Ready: asked again, nothing sent
    Unknown --> Switching: asked again / the saved switch is sent
    Published --> [*]
    Refused --> [*]
```

- **One page.** Two first publishes of one artifact share the saved request id
  that makes its page, so Nessa pages answers both with the same page.
- **One switch.** A request's switch names one version and one revision. It is
  saved before it is sent. Asking again sends that same switch, and never
  builds a new one.
- **"The page moved" does not answer a repeat.** The first try may be what moved it.
  The gateway reads whether this version ever went live, and answers from that.
  Moving a page between public and private removes its versions, so a version
  that is missing says nothing about a switch that was sent before.
- **No answer stays no answer.** The person is told that it is not known.
- **A refusal after a lost call settles nothing.** The first call may have made
  the page, so its request id stays saved and the next try uses it again.
- **A followed document asks by itself.** While typing is carried to a document's
  page, the gateway asks for each newer version through this same machine, over
  the revision it just read. It reads the page's live switch before sending and
  again before the switch to the new version, and stops when it is off. After
  going back, it asks only for a version saved later (PAGEPUB-025).
- Work for one artifact takes turns, in memory. Any call may still arrive late
  or twice.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `PublishedOnce` | A request's version goes live at most once. |
| `OnePage` | An artifact never gets two pages. |
| `TrueAnswers` | "Published" is said only if it went live. "Refused" is said only if it did not, and never will. |
| `DecidedOnWhatWasSeen` | A publish replaces only the version it was decided on. |

The model leaves out uploading, which nobody can see. A refusal while the page
is being made is in it, because an earlier call may have made the page. The negative controls are in
[page-publish.mjs](../../../../scripts/state-docs/probes/page-publish.mjs).
