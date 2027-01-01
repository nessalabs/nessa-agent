---
id: host-permissions-grant-by-dragging
title: Grant a macOS permission by dragging
kind: statechart
status: implemented
summary: Nessa guides a drag of its own badge into a System Settings privacy
  list; macOS makes the grant, and Nessa only reports what its probe sees.
parent: host
sources:
  - crates/nessa-permission-grant-core/src/guide.rs
  - crates/nessa-permission-grant-core/src/view.rs
  - crates/nessa-permission-grant-core/src/placement.rs
  - crates/nessa-permission-grant-core/src/watch.rs
  - src-tauri/src/permission_grant/application/session.rs
  - src-tauri/src/permission_grant/infrastructure/macos/drag.rs
  - src-tauri/src/permission_grant/infrastructure/macos/settings.rs
  - src-tauri/src/permission_grant/infrastructure/macos/probe.rs
  - src-tauri/src/permission_grant/infrastructure/macos/records.rs
  - src-tauri/src/permission_grant/infrastructure/surface.rs
  - src-tauri/src/platform/macos/display_link.rs
  - src/desktop/permissions/ui/grant-guide.tsx
  - src/desktop/permissions/ui/permission-grant-rows.tsx
  - src/panel/model/access.ts
  - src/panel/ui/use-panel-access.ts
  - src/host/permission-grant.ts
  - src/host/window.ts
  - protocol/defaults/macos-permissions.json
sourceRevision: "bbb5da1e295bf1f66bea29744d0a5268e6997714"
diagramLinks: {}
model:
  spec: tla/services/host/permissions/PermissionGrantGuide.tla
  config: tla/services/host/permissions/PermissionGrantGuide.cfg
  steps:
    Open: A feature's Allow… opens a new attempt; an already granted permission
      shows Granted at once.
    AskProbe: The watch asks the live probe for the attempt's permission.
    AskSettings: The watch asks where the System Settings window is now.
    AskSettle: A Granted guide asks to close after a short pause.
    Deliver: An answer arrives; one for an older attempt changes nothing.
    BeginDrag: A press on the badge starts a native drag of the app bundle.
    MoveDrag: The drag moves; the target is hot only over the located list.
    LetGo: The mouse button is up and macOS has not said where the icon landed, so
      the card takes it back.
    EndDrag: macOS accepts or refuses the drop and says where it landed; only an
      accepted drop on the located list counts as Dropped.
    Revoke: The person turns the permission off in System Settings.
    Close: The person closes the guide.
modelCheck:
  sourceRevision: "46c0f96462ad96263645111c5a1b49ddb8e17eb2"
  checker: tlc-1.7.4
  date: 2026-12-31T06:01:16.886Z
  config: tla/services/host/permissions/PermissionGrantGuide.cfg
  modelDigest: 47f959326ad46f1c2a97603f514c147b494765d84232e4a408e4d1a93a32605d
  states: 1645
  held:
    - GuideIsLatest
    - GrantedHasEvidence
    - HotOnlyWhileDragging
    - DroppedOnlyFromItsDrop
    - SettleOnlyForADoneGuide
    - ShownIsTheLatest
  broke: []
  unchecked: []
---
# Grant a macOS permission by dragging

Some macOS permissions (Screen & System Audio Recording, Accessibility) have no
prompt an app can raise: the person adds the app to a list in System Settings.
When a feature needs one, **Allow…** in Settings › Privacy and permissions ›
Access opens the right list and floats a small card beside it with a draggable
Nessa badge. While the badge is in flight a **Drop here** area covers the list.
macOS makes the grant and, for Screen Recording, asks the person to Quit &
Reopen. Nessa never calls a grant API. The one thing it changes is its own
entry that macOS no longer honours, cleared before the list opens.

The feature is macOS only for now: it has not been tried on Windows or Linux.
Off macOS the window wires no access port, so Settings shows no rows even in a
guide trial build, and the host's open command does nothing.

Everything is asked for Nessa, also when Nessa Panel asks: macOS checks the
panel's Screen Recording and microphone against the app that holds it, and its
Accessibility against the Nessa that started it
([why Nessa always starts it](../startup/menu-bar-panel-app.md)). So the badge
is Nessa.app from either app. While the panel does not count as Nessa, it asks
for no Accessibility.

Nessa Panel needs both and the microphone. It lists what is
missing [before the first message](../../../../../design/features/desktop/panel-access.md),
and its **Allow** opens this same guide. The main window needs neither today, so
setup asks for neither and the Settings rows stay hidden (`NEEDED_PERMISSIONS`
is empty).

The microphone has no list to drop an app on. Its catalog entry says it is
allowed by a prompt: **Allow** asks through macOS, and opens the microphone list
in System Settings when macOS will not ask again. The machine below is not used
for it.

Each guided permission is one entry in
[`protocol/defaults/macos-permissions.json`](../../../../../protocol/defaults/macos-permissions.json):
the privacy list it opens, whether it takes effect now or after a relaunch, the
native check that reads it, and the words the card shows. The host and the page
both read that file. The machine below is the same for every entry.

```mermaid card=lifecycle
stateDiagram-v2
    [*] --> Closed
    Closed --> Waiting: Allow… / new attempt, open the list, watch
    Closed --> Granted: Allow… and the probe already says yes
    state Guiding {
        [*] --> Waiting
        Waiting --> Dragging: Press and move the badge
        Dragging --> Dragging: Move / hot only over the located list
        Dragging --> Waiting: Refused, or taken somewhere other than the list
        Dragging --> Waiting: Let go, and macOS says nothing for 0.6 s
        Waiting --> Dropped: macOS reports that drop late, on the located list
        Dragging --> Dropped: macOS accepts the drop on the located list
        Dropped --> Dragging: Drag again
    }
    Dropped --> Closed: Settle after a pause, granted or not
    Guiding --> Granted: Probe of this attempt says yes
    Granted --> Closed: Settle after a pause
    Guiding --> Closed: Close
    Granted --> Closed: Close
    class Closed start
    class Waiting,Dropped waiting
    class Dragging working
    class Granted done
```

## One attempt owns the guide

Every **Allow…** starts a new attempt number. The pure step
(`GrantGuide::apply`) drops any watch answer, drag event or settle timer
carrying an older attempt, so a probe that was asked for Accessibility cannot
grant the Screen Recording guide that replaced it, and a settle timer from an
earlier grant cannot close a newer guide. The session runs the effects the step
returns (open Settings, watch, settle later) and shows the page only when the
view changes. It hands that view to the windows and the page inside the same
locked step that made it, stamped with a revision that grows by one each time. The model's
`ShownIsTheLatest` covers that hand-off inside the locked step. Delivery can
still reorder: a step on the main thread
draws at once while one from the watch thread is queued. So the windows and
the page each keep the last revision they drew and drop any older one, and the
page's first read of the view goes through the same check. That drop rule is
checked by the Rust and page tests named in PERMGRANT-002, not by the model.

## An entry left by an earlier install

macOS ties an entry to the app's signature. After an install under another
signature it refuses the app while the old switch still shows on, and dropping
the app on the list again changes nothing. So when **Allow** finds the permission
refused, the session closes System Settings, clears Nessa's entry for it (`tccutil reset`,
also the one an older Nessa Panel was given) and
opens the list afresh, once per permission in each run. A dropped Screen Recording
entry reads as `after-reopening` until the app reopens, and the panel then offers
Reopen instead of Allow. A failed clear is logged and the guide
opens all the same. A newer **Allow** or a
close ends a request still clearing, and a repeated one waits for that clearing.

## A drag that macOS never ends

System Settings can lose a drop while it reloads its list. macOS then never says
that the drag ended. The watch also reads the mouse button: once it has been up
for `LET_GO_AFTER_LOOKS` asks (about 0.6 s) during a drag, the card takes the
badge back. A late answer for that drag still counts. The next drag may be
refused because the last one is still open; then the session asks System
Settings to close, waits up to two seconds, and opens the list again. No drag
starts until its window is seen, or about 3 s have passed. Closing
ends the open drag. If System Settings stays open, that drag can stay open too,
and the next try asks again.

## Where the card and the target go

**Allow** makes the two guide windows, hidden, before anything else, so their
pages load while the old entry is cleared and System Settings starts. The card
shows once System Settings' window is there, at its place beside it. Only when
none shows within `UNOPENED_AFTER_MISSES` looks (about 3 s) does it show without
one.

Two things keep the card beside System Settings, because finding a window is
slow and following it has to keep time with the screen:

- The watch searches every `WATCH_EVERY` (50 ms) for the largest window of System
  Settings on the main layer, and reads the displays. It says which window to
  follow, and when none is there.
- At every refresh of the display the card is on (`each_frame`, a display link of
  the card's window on macOS) the host reads where that one window is and moves the card beside it. The card
  takes the same steps as the window, one refresh later. When no refresh came
  since the last search (the card is not on screen yet, or the display sleeps),
  the watch moves the card itself. The refreshes end before the card is hidden,
  because macOS sends none to a hidden window.

The access is asked apart from both, every `ASK_EVERY` (200 ms), because macOS
can take 10 ms to answer and the card would wait for it. A new place only moves
the windows: the pages are told a view only when something they draw changed.

A window missing for fewer
than `LOST_AFTER_MISSES` searches of the same attempt (about 0.4 s, as when Stage
Manager moves Settings between stages) is not reported, so the card and target stay where they were instead of
jumping. The host moves a guide window only when its frame changed and puts it
on screen without bringing Nessa forward or taking the keyboard. The Drop here area is the list pane: the
window less its 220-point sidebar and 52-point toolbar, inset by 10 points. It
exists only while dragging and only while the window is located; with Settings
closed or minimised the card sits at the bottom centre of the screen and
nothing is highlighted. The card is placed on the display that holds most of
the located Settings window, read again at every search, so moving Settings to
another display brings the card with it. A search that cannot read the
displays keeps the display already known; with Settings never located the card
uses the screen Nessa opened on.

## What counts as granted

Only the probe decides: `AXIsProcessTrusted` for Accessibility (live) and
`CGPreflightScreenCaptureAccess` for Screen Recording, which stays false until
Nessa is reopened. A drop that macOS accepts at a point on the located list
(the point macOS reports when the drag ends, not the last move; the list is
where the last watch located it, at most about 0.4 s old) moves the card
to Dropped ("Added…") and then
closes the guide after the same pause as a grant; it is never evidence of a
grant. A drop that another place accepts (a Finder folder, the Desktop) puts the
card back to waiting, because macOS reports only that someone took the file. macOS takes it from there (its own switch, its own Quit & Reopen), and
Settings › Privacy reads the status again when the guide closes. A card that
waited for a grant that never came (a switch left off, or an older Nessa
already in the list) stayed up forever, which read as broken.

## Tests never touch real permissions

Every check runs against fakes of the probe, System Settings, the surface and
the drag. On the page, the Settings rows take their access port from
`PermissionGrantsProvider`; tests and the Settings preview (`view=privacy`)
pass a fake one. No test opens System Settings or changes a permission.
