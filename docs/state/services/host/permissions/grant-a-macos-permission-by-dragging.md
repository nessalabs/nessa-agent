---
id: host-permissions-grant-by-dragging
title: Grant a macOS permission by dragging
kind: statechart
status: implemented
summary: Nessa guides a drag of its own badge into a System Settings privacy
  list; macOS makes the grant, and Nessa only reports what its probe sees.
parent: host
sources:
  - src-tauri/src/permission_grant/domain/guide.rs
  - src-tauri/src/permission_grant/domain/view.rs
  - src-tauri/src/permission_grant/domain/placement.rs
  - src-tauri/src/permission_grant/application/session.rs
  - src-tauri/src/permission_grant/infrastructure/macos/drag.rs
  - src-tauri/src/permission_grant/infrastructure/macos/settings.rs
  - src-tauri/src/permission_grant/infrastructure/macos/probe.rs
  - src-tauri/src/permission_grant/infrastructure/surface.rs
  - src/desktop/permissions/ui/grant-guide.tsx
  - src/desktop/permissions/ui/permission-grant-rows.tsx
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
    EndDrag: macOS accepts or refuses the drop.
    Revoke: The person turns the permission off in System Settings.
    Close: The person closes the guide.
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-19T02:11:31.145Z
  config: tla/services/host/permissions/PermissionGrantGuide.cfg
  modelDigest: bb61763261e18557a555f93483477c71fe5baba874faf20f64faae908010284d
  states: 1265
  held:
    - GuideIsLatest
    - GrantedHasEvidence
    - HotOnlyWhileDragging
    - DroppedOnlyFromItsDrop
  broke: []
  unchecked: []
---
# Grant a macOS permission by dragging

Some macOS permissions (Screen & System Audio Recording, Accessibility) have no
prompt an app can raise: the person adds the app to a list in System Settings.
When a feature needs one, **Allow…** in Settings › Privacy & Permissions ›
Access opens the right list and floats a small card beside it with a draggable
Nessa badge. While the badge is in flight a **Drop here** area covers the list.
macOS makes the grant and, for Screen Recording, asks the person to Quit &
Reopen. Nessa never calls a grant API and never changes a permission itself.

No feature needs either permission today, so setup asks for neither and the
Settings rows stay hidden (`NEEDED_PERMISSIONS` is empty).

```mermaid card=lifecycle
stateDiagram-v2
    [*] --> Closed
    Closed --> Waiting: Allow… / new attempt, open the list, watch
    Closed --> Granted: Allow… and the probe already says yes
    state Guiding {
        [*] --> Waiting
        Waiting --> Dragging: Press and move the badge
        Dragging --> Dragging: Move / hot only over the located list
        Dragging --> Waiting: macOS refuses the drop
        Dragging --> Dropped: macOS accepts the drop
        Dropped --> Dragging: Drag again
    }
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
view changes.

## Where the card and the target go

The watch asks every 33 ms where the System Settings window is (the largest
window of its owner's process on the main layer) and re-places the card beside
it, so the card follows a window the person moves. A window missing for fewer
than 12 asks (about 0.4 s, as when Stage Manager moves Settings between stages)
is not reported, so the card and target stay where they were instead of
jumping. The host moves a guide window only when its frame changed and puts it
on screen without bringing Nessa forward or taking the keyboard. The Drop here area is the list pane: the
window less its 220-point sidebar and 52-point toolbar, inset by 10 points. It
exists only while dragging and only while the window is located; with Settings
closed or minimised the card sits at the bottom centre of the screen and
nothing is highlighted.

## What counts as granted

Only the probe decides: `AXIsProcessTrusted` for Accessibility (live) and
`CGPreflightScreenCaptureAccess` for Screen Recording, which stays false until
Nessa is reopened. A drop that macOS accepts only moves the card to Dropped
("If macOS asks, choose Quit & Reopen"); it is never evidence of a grant.

## Tests never touch real permissions

Every check runs against fakes of the probe, System Settings, the surface and
the drag. No test opens System Settings or changes a permission.
