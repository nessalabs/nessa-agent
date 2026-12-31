---
id: host-panel-page-watch
title: Bring the panel back when a page in it hangs
kind: statechart
status: proposed
summary: While a page an agent made is on screen in the panel, the host asks the
  panel whether it still answers. When it stops, the host opens a new panel
  with the typed words, and the page waits for the person to try it again.
parent: host
sources:
  - docs/state/tla/services/host/PanelPageWatch.tla
  - design/features/desktop/panel-page-watch.md
diagramLinks: {}
model:
  spec: tla/services/host/PanelPageWatch.tla
  config: tla/services/host/PanelPageWatch.cfg
---
# Bring the panel back when a page in it hangs

A page an agent made runs in a frame inside the panel's window. A frame shares
its window's one thread, so a page that never finishes a step stops the whole
panel: nothing scrolls, and no button answers. Only the host, which is another
process, can still act.

One chart follows the panel's window.

```mermaid
stateDiagram-v2
    [*] --> Plain: the panel opens
    Plain --> Asking: a page comes on screen / tell the host first
    Asking --> Watched: the host watches / draw the page
    Watched --> Plain: the page leaves the screen / tell the host
    Watched --> Stuck: the page hangs
    Stuck --> Watched: it finishes in time
    Stuck --> Replaced: no answer to three asks in a row
    Replaced --> Waiting: a new window opens / give back the typed words, then forget them
    Waiting --> Asking: the person presses Try again
```

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether the panel still answers | the panel's host, by numbered asks. The window never judges itself |
| Which page is on screen | the window. It names the page to the host before it draws it |
| Which page stopped answering | the host, by its artifact and bytes, whichever card or dot drew it, until the person tries it again or the panel quits. A changed page may draw |
| Tabs, typed words, changed cards and unsent messages | the window. The host holds the latest copy it was sent, in memory only |
| Chats, views, timers and receipts | the gateway. The new window reads them again |
| Whether the panel is wanted on screen | the host. The tray, the keys and closing the panel change it |
| What is let go when the panel's page loads again | the existing page load hook in `src-tauri/src/lib.rs` |

## How it behaves

**Tell first, draw after.** The window sends the host the page's name together
with a copy of what the person has in the panel. It draws the page only after
the host answered that it watches. From then on it sends a new copy with every
change, each with a number, and the host keeps the one with the highest number.

**Asking.** The host asks every two seconds and only while a page is on screen.
An ask counts once the window's own loop has taken it, so a busy host is not
taken for a silent panel, and a computer that slept does not count its sleep.
Three asks in a row without an answer mean the window is stuck. Any answer
before the replacement begins starts the count again. A page that lets go only for
a moment now and then would never miss three in a row, so a panel that was late
for 8 of the last 15 asks is stuck too.

**Replacing.** The host closes the stuck window, waits until it is gone, and
builds the panel again with the same steps as at startup. The new window gets
the copy. The host keeps it until the window says that the words are back, so a
window that asks again gets it again. A message that was on its way shows as not confirmed, with Try again.
That sends it under its own id, so the gateway takes it once. If the old window was out of sight, the new one is too,
and it takes the keyboard only if the old one had it. If the person asked for the
panel meanwhile, it opens the way it always does. When the old window does
not go or the new one does not start, the whole panel starts again, and typed
words can then be lost.

**How long the copy lives.** It begins with the first page on screen. It ends
when the page leaves the screen, or when a new window has put the words back.
Words that arrive after that, but were sent before it, are not taken: they could
bring back a message the person has sent since.

**The page that stopped.** Its card says that it stopped and offers to try
again. One page is live in the panel at a time, so the host knows which one it
was. Another page shows its name and a button to open it.

What the old window still had under way counts for nothing: every word to the
host names the window and the page it is about. A panel that loads
again with a page on screen, as it does when its page process crashed, does not
draw that page by itself either.

**When the words do not fit.** The host keeps at most 4 MiB. When a copy is
larger, the window takes the page away and its card says that there is too much
unsent text to open a page.

**When the host does not answer.** The panel waits two seconds for the host at
its start. Then it opens without agents' pages, and everything else works. When
the answer comes later, the typed words still come back, beside whatever the
person has begun since.

## Why not a window of its own for the page

A page in its own window could never stop the panel. It would sit beside the
chat and not in it, and a window laid over the chat cannot follow its scrolling
without lagging behind.

## Rules the model checks

| Rule | Meaning |
| --- | --- |
| `TypeOK` | Every variable stays in its declared domain. |
| `NoPageHangsUnwatched` | A page is on screen only while the host watches that very page. |
| `AStoppedPageWaits` | A page that stopped answering is not drawn again until the person asks. |
| `WordsAreSafeBeforeThePage` | What the person had typed is with the host before the page is drawn. |
| `WordsTheHostHasComeBack` | The new window has the newest words that reached the host. |
| `WordsNotPutBackAreStillHeld` | Until a new window has put the words back, the host still has them. |
| `NoOldWordsAreHeld` | Once the page is gone or the words are back, the host holds no copy. |
| `NothingIsWatchedForNothing` | Once a page is gone, the host stops asking. |

The model lets a page hang and recover at any moment, lets messages arrive in
any order, and lets the host replace a window that was only slow. It counts asks,
not seconds. It has one page and does not follow visibility, a crash or quitting;
tests hold those. Words typed in the instant before a page hangs can be lost if
they never reached the host.
