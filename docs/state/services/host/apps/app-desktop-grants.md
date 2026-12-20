---
id: host-app-desktop-grants
title: Let an installed app show notifications and a tray item
kind: statechart
status: implemented
parent: host
summary: An installed app may post notifications and keep one tray item only
  while this computer's grants allow it. Nessa writes the grants; the app's own
  process owns what is up, takes it back when a grant goes, and routes a click
  only to something still up and granted.
sources:
  - docs/state/tla/services/host/apps/AppDesktopGrants.tla
  - crates/nessa-app-package/src/domain/desktop.rs
  - crates/nessa-app-package/src/infrastructure/cedar/policies.cedar
  - src-tauri/src/app_grant_audit.rs
  - crates/nessa-desktop-notices/src/lib.rs
  - crates/nessa-desktop-notices/src/freedesktop.rs
  - src-tauri/src/installed_apps.rs
  - src-tauri/src/app_launchers.rs
  - src-tauri/src/bin/nessa-app-host/main.rs
  - src-tauri/src/bin/nessa-app-host/desktop.rs
  - src/desktop/installed-apps/ui/installed-apps-tab.tsx
diagramLinks: {}
model:
  spec: tla/services/host/apps/AppDesktopGrants.tla
  config: tla/services/host/apps/AppDesktopGrants.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-02T10:04:56.963Z
  config: tla/services/host/apps/AppDesktopGrants.cfg
  modelDigest: 5bfe5eb96b934e648c8e14b79c032b7b26a80fe5ea6d96d497ab2184f155476d
  states: 877
  held:
    - TypeOK
    - NoticesOnlyWhenGranted
    - TrayOnlyWhenGranted
    - UpIsOwnedWhileRunning
    - WithinLimits
    - NothingAfterLeaving
    - UninstallLeavesNothing
    - NoMisroute
    - RevokeTakesEffect
  broke: []
  unchecked: []
---
# Let an installed app show notifications and a tray item

An installed app runs as its own process, `nessa-app-host`, with its own Dock
or taskbar entry. Its manifest may ask for two things on this computer:
`"desktop": ["notifications", "tray"]`. Asking grants nothing. The person
grants them by leaving them on and pressing Set up on the app's setup sheet
(PLUGIN-004); the host grants only what the verified bytes ask for, so the
sheet can narrow a grant and never widen it. They can turn either off, or on
again, on the app's row in Settings › Workspace › Apps.

## Who owns what

| Fact | Owner | Everyone else |
| --- | --- | --- |
| What the app asks for | its manifest, pinned by the reviewed digest | reads it from verified bytes |
| What this computer grants it | `grants.json` in its launcher, written only by Nessa (`InstalledApps`) | the app's host reads it through its `GrantsSource` port |
| What those grants allow, now | Cedar (`AppDesktopPolicyEvaluator`, `nessa-app-package/src/infrastructure/cedar`) | the host and Settings ask it on every call |
| Every change to the grants | the audit journal `installed-apps-grants.jsonl` in Nessa's config folder | kept before a change is reported done |
| What is up: its notices and tray item | the app's host (`AppDesktop`), under one lock | the page asks it |

The grants file holds facts, not a verdict: the digest it was made for and
what was granted. Cedar draws the conclusion from them, what the manifest
asks and the digest of the bytes that run (policies `app.notify.granted`,
`app.tray.granted`, `app.localCode.granted`). A host running other bytes
(the app was installed again from another client, never reviewed here) is
allowed nothing until the person turns it on. A missing or unreadable file
allows nothing.

A launcher rebuilt for a new Nessa (same bytes, new host binary) keeps its
grants file, as it keeps a dynamic app's credential.

What the setup sheet accepted reaches the host as `installed_app_accept`
(app, package, digest, accepted). The host verifies the bytes itself and
keeps only accepted ∩ what the manifest asks for, keyed by the app and that
digest; the sheet can narrow, never widen. Placing those exact bytes
consumes it and writes the grants with cause `setupSheet`. Placing other
bytes keeps what was granted for them, and grants made for older bytes are
taken back. An acceptance whose gateway install then fails stays keyed by
its digest, so it can only ever grant what the person accepted for those
bytes. Running the app's own program, turned on later from Settings, asks
in its own system dialog first.

```mermaid
stateDiagram-v2
    [*] --> Denied
    Denied --> Granted: Set up pressed with it on, or turned on in Settings / grants.json written
    Granted --> Denied: turned off in Settings / grants.json written
    state Granted {
        [*] --> Quiet
        Quiet --> Up: page posts, within limits
        Up --> Up: page posts or takes one back
        Up --> Quiet: last one taken back or dismissed
    }
    Granted --> Applied: the host's watch reads the file
    note right of Denied
        Applying a revoke takes back every notice
        and the tray item at once, under the lock.
    end note
```

## The page's API

The host gives every app's page a frozen `window.nessaApp`:

- `notify({ tag, title, body })` posts or replaces the notice `tag`.
- `withdraw(tag)` takes it back.
- `tray.set({ tooltip, items: [{ id, label }] })` shows or replaces the one
  tray item; `tray.clear()` removes it.
- `granted()` answers which of the two Cedar allows now.
- A `nessaapp` event on `window` says `{ kind: "notice", tag }` when a notice
  is clicked, or `{ kind: "tray", item }` when a menu item is picked.

Each call goes to the host as a `POST /.nessa/desktop` on the app's own
origin, the one place its page may reach. A call that is not granted, or is
past a limit, is answered with why, and changes nothing.

## Limits

One app cannot flood the person:

- At most 8 of its notices are up at once. A 9th takes back the oldest
  first, so notices the person dismissed long ago never block a new one (the
  system does not tell every app when one is dismissed). If the system will
  not take the oldest back, it stays the app's, to be taken back on a revoke,
  and the 9th is refused as `system`.
- At most 10 posts a minute, and 20 tray changes a minute.
- A title is cut at 120 characters, a body at 240 (the notice owns these), a tag is at most 64 bytes.
- A tray item has at most 8 menu items, each label cut at 40 characters, and
  a tooltip cut at 64.
- A call is at most 4 KiB.

## Clicks

A click comes from the system on its own thread, and can arrive after the
notice was taken back or the grant revoked. It reaches the page only when
the notice is still up and notifications are still granted. A tray menu is
numbered each time it is set; a pick from an older menu is dropped. A click
also brings the app's window forward.

## Revoke, stop and uninstall

- **Turned off** in Settings: Nessa writes the file. The host's watch reads it
  within a quarter second and, under the lock, takes back every notice (or the
  tray item). A post waiting on the lock runs after, and is refused.
- **Stop** asks the process to end (SIGTERM, or the window's close on
  Windows). The host takes everything back before it exits, and posts nothing
  after.
- **Uninstall** stops the app first, so it has taken everything back, and only
  then removes the launcher with its grants.
- **Killed outright**: the tray item goes with the process; its notices stay
  until the app starts again, which takes back whatever an earlier run left
  up. On Linux the notification service cannot find an earlier run's
  notices, so these stay until dismissed.

## Audit

Every change to an app's grants is one line appended to
`installed-apps-grants.jsonl` and synced to disk before it is reported done:
the app, the digest before and after, what was granted before and after, the
cause (`setupSheet`, `settings`, `newBytes`, `removed`) and the initiator
(`person` for the setup sheet and Settings, `nessa` for new bytes and removal). A
change that grants more is undone when its line cannot be kept; one that
takes away stays taken away, and both report the failure. The file outlives
the app.

Every decision Cedar makes in the app's host is kept too: one synced line in
the launcher's `decisions.jsonl` with the app, the digest, the action
(`notify`, `showTray`, `runLocalCode`), the outcome and the cause
(`pageAsked`, `started`, `grantsChanged`), written before the host acts. An
allow that cannot be kept does nothing (`unrecorded`); a deny, and the
cleanup a revoke does, go ahead and log the failure. The file is carried
through a launcher rebuild. Before Nessa removes a launcher it moves the
file to `.decisions/<app>.jsonl` beside the launchers, so the launcher never
takes the only copy with it; a move that fails refuses the removal. Set-aside
files are appended to `installed-apps-decisions.jsonl` in Nessa's config
folder and dropped once kept: after each removal and each check of which
apps are installed, so one the audit could not take waits for the next. A
click routed to the page is checked the same way but not recorded.

A notice the system will not take back on a revoke stays the app's: it is
tried again with each read of the grants, and as the app quits. So does a
post the system did not confirm (one whose answer did not come in time):
the page is told `system`, but the notice may show, so the host keeps it,
not live, and takes it back with the next read. macOS takes it back by its
name. Linux names a notice only in its answer, so one never answered cannot
be found: its withdrawal, and posting its tag again (which could show a second), are refused for the rest of the run, and it keeps
counting toward the limit until the app quits.

## What each platform does

| | Notifications | Tray item |
| --- | --- | --- |
| macOS | User Notifications, under the app's own bundle name and icon; the system asks once | menu bar item with the app's icon |
| Linux | the session's `org.freedesktop.Notifications`, under the app's name | the desktop's status area (needs an AppIndicator host) |
| Windows | not yet: `granted()` says so, and `notify` answers `unsupported` | notification area |

## Model

`AppDesktopGrants.tla` checks, for one app: notices are up only while
notifications are applied, the tray only while the tray is applied, nothing
is up once the app leaves or is uninstalled (unless it was killed), at most
`MaxShown` are up (a full list makes room by taking one back), no click
reaches the page for something not up and granted, and a revoke reaches a
running app. The model's `applied` set is what Cedar allows under the file
the host last read; the Cedar policies themselves are tested in the
adapter's unit tests.

The per-minute rates and the size cuts are not in the model: they are
plain counters, checked by the unit tests in `desktop.rs` and
`nessa-app-package`'s `domain/desktop.rs`.
