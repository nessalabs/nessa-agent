---
id: gateway-kept-pages
title: Keep an agent's page in the panel
kind: statechart
status: implemented
parent: gateway
summary: A person can keep a page an agent made. It gets its own dot in the
  panel's strip. The artifact store holds the list for each person. Deleting the
  page takes it out of every list. The panel shows the list its follow told last
  and learns it from nowhere else.
sources:
  - docs/state/tla/services/gateway/KeptPages.tla
  - design/features/agents/chat-views.md
  - crates/nessa-artifacts/src/application/kept_pages.rs
  - crates/nessa-artifacts/src/infrastructure/sql/kept_pages.rs
  - crates/nessa-chat-artifacts/src/kept_pages.rs
  - crates/nessa-gateway-work/src/artifacts/kept_pages.rs
  - crates/nessa-gateway-work/src/following/kept_pages.rs
  - src/conversation/application/kept-pages.ts
  - src/panel/ui/use-kept-page-tab.ts
diagramLinks: {}
model:
  spec: tla/services/gateway/KeptPages.tla
  config: tla/services/gateway/KeptPages.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-31T01:56:18.625Z
  config: tla/services/gateway/KeptPages.cfg
  modelDigest: 2b786bfa908e1c7aa856ea69c33271c6080f3186f754ae599fd7754312ae44fd
  states: 424
  held:
    - KeptIsThere
    - WithinLimit
    - OnScreenIsKept
    - Settled
  broke: []
  unchecked: []
---
# Keep an agent's page in the panel

A page an agent made sits in the chat that showed it. Keep gives it a dot of
its own in the panel's strip, so the person finds it without the chat.

One chart follows one page for one person.

```mermaid
stateDiagram-v2
    [*] --> NotKept
    NotKept --> Kept: Keep, page there and fewer than 8 kept / added last
    NotKept --> NotKept: Keep, 8 kept or page gone / refused, nothing changed
    Kept --> Kept: Keep of another version / that version, same place
    Kept --> Kept: Keep of the same version / same place, the title it was asked with
    Kept --> NotKept: dot closed
    Kept --> [*]: page deleted / its rows go with it
```

## Who owns what

| Fact | Owner |
|---|---|
| Which pages a person keeps, in which version and order | the [artifact store](artifact-store.md), in the table `kept_pages` beside the opened marks |
| The page, its versions and bytes, and whether it is there | the same store |
| Who may read and change a list | the door `artifacts.list` has: a person's own window, for the list of the person signed in. A plugin, a guest, a visitor and a paired device are refused, and no agent's tool reaches it |
| Whether the person may read the page | Cedar's `ArtifactRead`, asked when it is kept and each time its bytes are read |
| Which dot is on screen, and the live page | the panel |

A row holds the person, the page, the version, its place and the title the card
had. The size and digest are read from the version, so the row does not repeat
them. No row names an organization, as an artifact is in only one.

## Changing the list

`keptPages.add {artifactId, version, title}` and `keptPages.remove {artifactId}`
change the caller's own list and answer only that it was done. Sent again they
change nothing more.

One transaction locks the artifact, then the person's list, checks the limit and
writes. A delete locks artifacts only, so the two never wait for each other in a
circle. Every way an artifact is deleted, its chat included, goes through the
store's one removal, which takes the kept rows with it.

The agent changing its page moves no row. The card in the chat shows the version
that was newest when it was shown, and a kept page is that version until the
person keeps a newer card.

Keeping writes no audit record. It is the person's own arrangement of their own
panel, it gives nobody access, and closing or keeping again undoes it. The delete
of the artifact is recorded as before.

## Learning the list

The panel learns its list from `keptPages.follow` and from nowhere else. Each
picture is the whole list, and the pictures come in order, so no list can overtake
a newer one and the list needs no revision. Adding, removing and deleting all go
through the store's change signal, which wakes the follow.

The answer to the panel's own call never changes a dot. It ends the wait, or gives
the reason nothing changed. A lost answer needs no repair, as the next follow
begins with the whole list. A store that comes back from a backup brings its lists
and its artifacts of the same moment.

When a gateway is given to a new person, the kept rows stay with the old one, as
the opened marks do. The new person starts with no kept pages.

## In the panel

The dots of kept pages come after the chats and before an update. Each is a
small square, so it does not look like a chat, and says the page's title when
pointed at. On screen, the strip names the page beside the first letter of its
title on a plain square, as it names any tab.

The dot draws the page at full height. It is drawn by the
panel's [one live page](../host/panel-page-watch.md), so it stops when the person
leaves it, starts afresh when they come back, and a page that hangs brings the
panel back. After that the panel shows the chat, not the page that hung.

A page that hung is remembered by what it is, the artifact and its bytes, not by
the card that drew it. So one that hung in its card does not hang the panel again
from its dot until the person tries it again.

The page here has no buttons for the agent, because it belongs to no turn, and no
composer. When its dot goes away while it is on screen, the chat takes its place.

Closing the dot takes the page out of the list, as with any other dot. The page stays in its chat and in the Library. The shortcut that closes a tab only
goes back to the chat, so a slip of the keyboard never removes a page. On macOS
the app's menu hears that shortcut while the page has the keyboard. Elsewhere the
page keeps its keys until the person clicks outside it, as any framed page does.

Going back to the chat opens the page its card had open, as coming back from
Messages does. When another chat opens for any reason, the kept page leaves.

## Rules the model checks

The model has two pages, a limit of one, one panel, every other window of the same
person, deletes, and one lost connection, after which a backup may have come back.

| Rule | Meaning |
|---|---|
| `KeptIsThere` | A kept page can be opened: a deleted page is in no list, also after a backup came back. |
| `WithinLimit` | A list never holds more than the limit. |
| `OnScreenIsKept` | The page on screen has a dot. |
| `Settled` | With nothing on its way, the panel shows the gateway's list. |

The negative controls are in
[kept-pages.mjs](../../../../scripts/state-docs/probes/kept-pages.mjs).

The model leaves out the version and the order of the pages, other people, and a
share that ends. A page whose share ended keeps its dot, and opening it says that
it could not open.

## Further reading

- [Bring the panel back when a page hangs](../host/panel-page-watch.md)
- [A view in the chat and its presses](agent-view.md)
