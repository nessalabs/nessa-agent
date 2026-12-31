# The panel comes back when a page in it hangs

## User intent

An agent can show a small page it made itself in the panel. A page like that can
be wrong, and one that never finishes a step must not cost the person the panel.
The panel comes back by itself within seconds, with what they had typed, and the
page says that it stopped and offers to try again.

Sources:

- Saurav, 2026-12-29: "can we allow for agents to have custom views to show
  there like widgets?" The [plan](../agents/chat-views.md) made a hanging page
  a blocker for that.
- Issue #3277, step 8.
- State page: [bring the panel back when a page in it hangs](../../../docs/state/services/host/panel-page-watch.md).

## Observations and assumptions

- A framed page shares its window's thread, also from another origin and in a
  sandbox. Measured on 2026-12-30: a page busy for 6 seconds stopped the page
  around it for 6.0 seconds in WebKitGTK 2.52 and in Chromium 159.
- A new WebKitGTK view next to a stuck one was ready in 0.6 seconds.
- Not measured on a Mac yet.
- The panel's host is a process of its own and is not stopped by the page.
- Pictures in an unsent message, what was typed into a question's or a timer's
  own field, and a reply to selected words that was not sent are not in the copy.
  The panel says when a picture was lost.
- A message asked from beside a text field in another app loses that field when
  the panel is replaced, as it does whenever the panel loads again. It is sent
  as a plain message then.

## Requirements

- **PANELWATCH-001** [model]: A page an agent made is on screen in the panel only while the host watches that very page and already has a copy of what the person was doing.
  Model rules: host-panel-page-watch#NoPageHangsUnwatched, host-panel-page-watch#WordsAreSafeBeforeThePage, host-panel-page-watch#NothingIsWatchedForNothing
- **PANELWATCH-002** [model]: When the panel stops answering with such a page on screen, a new panel opens with the same tabs, the newest typed words that reached the host, changed cards and unsent messages. A message that was on its way says that it is not confirmed, and trying it again sends it once. After a page that never lets go, that takes at most ten seconds.
  Model rules: host-panel-page-watch#WordsTheHostHasComeBack, host-panel-page-watch#WordsNotPutBackAreStillHeld, host-panel-page-watch#NoOldWordsAreHeld
- **PANELWATCH-003** [model]: A page that stopped answering says so in its place and is drawn again only when the person presses Try again or the agent changes it.
  Model rules: host-panel-page-watch#AStoppedPageWaits
- **PANELWATCH-004** [test]: The new panel is on screen only if the person still wants the panel there, and takes the keyboard only if the old one had it.
- **PANELWATCH-005** [test]: A computer that slept, a busy host and a slow page that answers in time replace nothing. A page that keeps the panel from answering for most of half a minute counts as stopped.

## Plan

- [x] `model` The TLA+ model with its broken versions in
  `scripts/state-docs/probes/panel-page-watch.mjs`.
- [x] `test` The host's rules in `crates/nessa-panel-watch-core`: every order of
  the model's events, with a clock the test holds.
- [x] `test` The window's side: tell first, draw after, keep the words, and send
  what was not confirmed once (`src/composition/panel-pages.test.ts`).
- [x] `eval` A page that hangs in the built panel on Linux
  (`panel-comes-back-from-a-hanging-page`).
- [ ] On a Mac: a page that hangs, the panel back with the typed words.

## Adversarial review

- An independent review on 2026-12-30 found that the first model proved the typed
  words safe by assuming that they had arrived. The window now hands them over
  before the page is drawn, and the host decides only by what it can see.
- A second review found that the host gave its only copy away before the new
  window had it, and that a late copy could bring back a message already sent.
  The copy now has a stated beginning and end, and the model checks both.
- Starting the whole panel process again was considered. It would also take down
  the menu bar icon, the keys and the copy of the typed words, so it is only the
  fallback.
