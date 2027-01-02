---
id: "host-startup-menu-bar-panel-app"
title: "run the menu-bar panel as its own app"
kind: "statechart"
status: "implemented"
sourceRevision: "84b75c47426dff7a62a2b667fb04ed82abdfb946"
summary: "Nessa is a regular app with a Dock icon; the floating panel is a
  separate menu-bar-only app inside Nessa.app that Nessa starts and keeps
  current."
parent: "host-startup"
sources:
  - "src-tauri/src/lib.rs"
  - "src-tauri/src/roles/mod.rs"
  - "src-tauri/src/roles/nessa_side.rs"
  - "src-tauri/src/roles/panel_side.rs"
  - "src-tauri/src/app_link/infrastructure/socket.rs"
  - "src-tauri/src/app_link/infrastructure/disk.rs"
  - "src-tauri/src/app_link/ports.rs"
  - "src-tauri/src/app_link/mod.rs"
  - "src-tauri/src/app_link/ending.rs"
  - "src-tauri/src/app_link/replica.rs"
  - "src-tauri/src/gateway/infrastructure/commands.rs"
  - "src-tauri/src/updater.rs"
  - "src-tauri/src/app_link/infrastructure/process.rs"
  - "src-tauri/src/settings/storage.rs"
  - "src-tauri/src/local_data.rs"
  - "scripts/desktop/panel-bundle.mjs"
  - "src-tauri/src/panel.rs"
  - "src-tauri/src/tray.rs"
  - "src-tauri/src/shortcut.rs"
  - "src-tauri/src/shortcuts.rs"
  - "src-tauri/src/desktop_window.rs"
  - "src-tauri/src/platform/macos/mod.rs"
diagramLinks:
  Setup: host-startup-complete-setup-choose-an-agent-and-learn-the-shortcut
model:
  spec: tla/services/host/startup/MenuBarPanelApp.tla
  config: tla/services/host/startup/MenuBarPanelApp.cfg
  steps:
    LaunchNessa: Nessa starts, regular, with its Dock icon, and starts the gateway.
    PanelShows: The panel shows itself for setup's finish and tells Nessa it is on screen.
    FinishSetup: Setup records completion once the panel said it is on screen, and
      sends Nessa's state.
    ReplaySetup: Settings opens setup again, and Nessa sends its state.
    LaunchPanel: Nessa launches the panel app because it could not connect to one
      and the one it launched before is not running.
    PanelStarts: A launched panel is up and answers as the running one, or ends
      because another already does.
    PanelLaunchedAlone: The panel app is opened on its own (login, Finder) after setup is done.
    Connect: Nessa connects, names the panel build on disk, and sends its state as
      it is now. On macOS a panel it did not start leaves instead, unless it is
      in use.
    PanelIsFree: The panel is no longer in use, and leaves if this Nessa did not start it.
    PanelReads: The panel applies the next state, numbering gateway startup itself.
    PanelAsksInstall: The panel asks Nessa to install the update it offers.
    QuitNessa: Nessa quits or crashes; the panel keeps running.
    InstallUpdate: Nessa installs an update, which replaces both apps on disk, and restarts.
    ReplacedOnDisk: Both apps are replaced on disk while Nessa keeps running the old version.
    PanelSeesClose: The panel sees Nessa's connection close and falls back to an
      unconnected state.
    GraceEnds: Nessa did not come back in time, so the panel reports the install failed.
    QuitPanel: The panel quits; Nessa keeps running.
    GatewayStops: The gateway stops, and Nessa sends its state.
    NessaStartsGateway: Nessa starts the gateway again.
    PanelReconnects: The panel finds the gateway stopped.
modelCheck:
  sourceRevision: "46c0f96462ad96263645111c5a1b49ddb8e17eb2"
  checker: tlc-1.7.4
  date: 2026-12-31T06:35:27.744Z
  config: tla/services/host/startup/MenuBarPanelApp.cfg
  modelDigest: ba0f1ec599867d0a0d5f7562592ddc859644b97c2ad16b2e82e1a5c93b81d9a2
  states: 1978
  held:
    - TypeOK
    - OnePanel
    - GatewayByNessa
    - PanelAfterOffer
    - CheckedPanelIsCurrent
    - AboveNeedsLink
    - AboveMatchesSetup
    - PageShowsNessasGateway
    - InstallNeverStranded
    - RecordedOverShownPanel
    - PanelCountsAsNessa
    - Witness
  broke: []
  unchecked: []
---
# run the menu-bar panel as its own app

Nessa and the floating panel are two apps in one download. **Nessa** (`Nessa.app`)
is a regular Mac app: it has a Dock icon, an app menu and a place in the app
switcher from launch until it quits, and closing its window only hides it.
**Nessa Panel** (`Nessa.app/Contents/Library/LoginItems/Nessa Panel.app`) is a
menu-bar-only app (`LSUIElement`): it never has a Dock icon, and it owns the
menu-bar item, the floating panel window and the global summon shortcut. It also
owns the keys held to ask, the bar shown meanwhile and the sending
([rules](../../../../../design/features/desktop/hold-to-ask.md)), so asking works
while Nessa is closed, though typing and clicking for the person then does not
(see [whose access it is](#whose-access-it-is)).

Each process owns its own facts. Nessa owns launching from the right place,
first-run setup, the gateway's startup, updates and the desktop window, and
every process-wide service the desktop serves: the in-app browser's profile and
its agent bridge socket, and the installed apps watcher. Both apps run the same
crate, so these are named once as duties (`app_link::Duty`) and each startup
step asks whether its role owns the duty instead of checking the role itself;
the panel owns none of them. The panel owns its window, its tray item and its
shortcut registration. The
settings file, the shortcuts file and the gateway credential are files both
read; each field has one writer.

The two apps talk over one connection. The panel listens on a loopback port
and writes the port and a random token to `panel-link.json` in Nessa's private
config folder, and removes that file when it quits if it is still its own.
Nessa connects and sends a fresh nonce, the size and modified time of the panel
executable on disk now and when this Nessa started, its version for the log and
a random number for this run of
Nessa. Neither side sends the token itself: the panel answers with a hash of
the token, its role and Nessa's nonce, plus a nonce of its own, and Nessa
answers that the same way only after the panel's proof checks out, so a
process that took a stale port learns nothing and gets nothing. Only then
does the panel decide what to say. The panel accepts the Nessa that came with its own build, even after the app was
replaced on disk under both of them. Two builds can carry the same version number, so the number decides nothing. A development Nessa also names its gateway home, and a panel that uses another one leaves whatever its build; the model does not cover that. For a Nessa of another build it says
it is leaving and exits when it is not the build on disk, so Nessa can start
the new one, and otherwise refuses to link: that is an old Nessa still running
after the app was replaced, which links again once it restarts. When Nessa starts the panel it keeps trying for a few
seconds. On every fourth try it launches the panel on disk, unless the panel it
launched before is still running, so a launch that ended because the leaving
panel had not exited yet is tried again, and a panel that is slow to start is
waited for. A second launch would not be harmless there: a panel turns away
another only once it is up, so panels that start together all stay. A panel
that needs longer than those few seconds is linked by the look for the link
file described next. While it runs,
Nessa also looks for the link file every two seconds without launching
anything, so a panel that restarted or was opened at login links up without
Nessa being reopened. Quitting Nessa Panel is therefore not undone by Nessa.

Nessa follows the panel it started until that process ends, and writes how it
ended to the log. Only a crash is undone: a signal nobody sends to end an app,
or a fault the program stopped on. Nessa then starts the panel again after 1, 5
and 30 seconds, at most three times in ten minutes, without opening it
(`app_link/ending.rs`). The model's `LaunchPanel` covers this start like any
other, since it may happen whenever no panel runs.

## Whose access it is

macOS counts the panel's access as Nessa's only while the Nessa that started it
runs. So on macOS the hello carries Nessa's process id, and a panel whose parent
is another process links and then asks that Nessa to start it again, saying
whether it is on screen. Nessa tells it to leave, starts the panel once the link
closes, and asks it to show if it was. This replaces the panel after Nessa
restarted, after macOS's Quit & Reopen and after it was opened by hand. A panel
the person wants reopened takes the same way.

A panel in use does not ask yet: leaving would lose what only its page holds, such
as words not sent, a message that failed, an edit or an answer on its way, and a
question asked by holding the keys. The page says when that changes, and taking
such a question counts as use until the page says otherwise. When Nessa tells it to
leave it looks again, and says it stays if it is in use by then. Once the app was
replaced on disk, Nessa lets the panel stay, because it would start the new build,
which it cannot link to. A new panel that does not start is tried three times.

Both sides log who asked, why, and what came of it. The model covers macOS;
elsewhere a panel stays with the next run of Nessa. The model replaces a free
panel in one step, and leaves the reopening a person asks for to the tests.

The same rule holds one step up: macOS does not count what Nessa starts as
Nessa's when another process started Nessa as its child, even after that process
ended. So a bundled Nessa is opened through macOS (`open -n`), also when it
restarts itself after an update; `open` passes its environment on. An older
Nessa's update still starts the new one as its child. So a bundled Nessa first
starts a small process, asks macOS who answers for it, and opens itself again
once when the answer is not Nessa. One started from a terminal stays. macOS
answers only through `responsibility_get_pid_responsible_for_pid`, which it does
not document; when it is missing, Nessa goes on as it is.

## What crosses the link

Nessa does not send the panel events about its own facts. It sends its
**state**: whether setup is on screen (from when its page reveals it until it
is gone), the update it found, gateway startup, and how many times setup was
recorded in this run, which tells the panel's page to read the chosen agent
again, and whether an install is running. A state too long for one line
drops the update's notes and keeps the offer; no line is written longer than
the other side reads. It sends it first on every connect and again whenever one of those
changes, and it reads the state at the moment it sends, under the same lock as
the connection, so the last state the panel has is what is true in Nessa. The
panel keeps one copy of that state and nothing else: the panel window's level,
the update offer, and the gateway startup its page reads with
`gateway_startup` all come from it. The panel numbers gateway startup itself,
because a restarted Nessa starts counting again and the page keeps only the
newest number. When the connection closes, because Nessa quit or crashed, the
copy goes back to "not connected": not above setup, no update (the page
takes an offered update's notice down), and gateway startup unmanaged, which sends the page back to its own readiness probe. The panel applies
each change and tells its page about it in one turn, so an older close cannot
overtake a newer offer; every message from a connection is handled in that same
turn, after checking that the connection is still the current one, so a late
progress or failure from an old Nessa cannot touch a newer one's install. A new connection takes its number inside that turn too, so numbers are handed out in the order connections are applied. It remembers the setup count per run of Nessa, so the
same Nessa reconnecting does not announce a setup twice, and when the same
Nessa returns while the panel was waiting on an install, the first state says
whether that install is still running; if not, the page is told it stopped.
**Try again** on a failed startup is passed to Nessa, which owns the retry.

The panel's own facts that Nessa needs are asks with an answer, and so are
Nessa's asks of the panel. Setup's flight to the menu-bar icon asks the panel
where its tray icon is, because the tray is the panel's; with no panel linked
the answer is none and the flight aims at the top right corner. Setup's
finish asks the panel to show and waits for it to say it is on screen, or could not be,
before it records completion; a panel that never answers within five seconds,
or whose connection closes first, leaves setup open with its error, as a panel
that failed to show always has.
The panel's install ask names the version it offered, and Nessa installs only
the release it holds under that version; a retry of an offer from a Nessa that
was since replaced is refused, and nothing is downloaded. The page keeps the
latest offer it was told of, or its withdrawal, in every stage; a failed or
refused install falls back to that offer when it is another release not turned down this launch, so a newer
release replaces the failed tab instead of its retry being refused for ever. The
page's catch-up read on mount is dropped if an offer or withdrawal arrived
while it was in flight.
An install the panel asks for is in flight until Nessa reports a failure or
the panel is replaced: an install that worked restarts Nessa on a new build,
and the new Nessa tells the old panel to leave. So if another run of Nessa
links on the same build, or no Nessa comes back within 30 seconds of that
close, the panel reports that the install did not happen. The same run of
Nessa linking again keeps the install in flight. Each answer goes back only on
the connection its ask came in on. The panel's error screen restarts or
quits the panel itself.

Both apps find what Nessa ships through one place, `app_link::NessaPlace`,
made once at startup from the running executable: Nessa's resources (the
`runtime` folder with the `nessa` executable the gateway, vault and SSH hosts
run) and the folder holding Nessa's executables (where `nessa-app-host` sits).
The panel's own resource folder is never used for them: on macOS the helper's
`Resources` holds only its icon, so it reads the enclosing app's
`Contents/Resources`; on Linux Tauri names the resource folder after the
product, so the panel asks for Nessa's (`NESSA_PRODUCT_NAME`, taken from the
effective Tauri config at build time) rather than its own.

Launching the other app's executable is only for starting it: Nessa launches
the panel when it cannot connect, and the panel launches Nessa for **Open
Nessa app** when Nessa is not connected.

```mermaid
stateDiagram-v2
    state Nessa {
        [*] --> Off
        Off --> Setup: Launch [setup not done]
        Off --> Ready: Launch [setup done]
        Setup --> Lesson: Setup window open / launch the panel above setup
        Lesson --> Ready: Finish / record completion, show the panel
        Ready --> Off: Quit, or install an update and restart
        Setup --> Off: Quit
    }
    state Panel {
        [*] --> PanelOff
        PanelOff --> Running: Launched by Nessa, or opened alone [setup offered it]
        PanelOff --> PanelOff: Opened alone [setup not done] / open Nessa, exit
        Running --> Running: Second launch / toggle the panel, unless Nessa launched it
        Running --> Running: Nessa connects / take Nessa's state as it is now
        Running --> Running: Nessa's state changes / take the new state
        Running --> Running: Connection closes / not connected: below setup, no update, unmanaged startup
        Running --> PanelOff: Nessa names another build or gateway home / say leaving, exit
        Running --> PanelOff: This Nessa did not start it and it is free, or the person reopens it / Nessa starts it again
        Running --> PanelOff: Quit Nessa Panel
    }
```

When Nessa is ready it connects to the panel. If the panel came from the
bundle an update replaced, or a development Nessa names another [gateway home](../../../../../design/features/host/gateway-home.md) than the panel uses, it exits and Nessa launches the new one.
A panel that is running when Nessa quits keeps running; its **Open Nessa app**
launches Nessa again.

The panel never starts the gateway and never runs setup. While Nessa is
connected the panel shows Nessa's gateway startup; while it is not, its page
probes the gateway itself and shows that it is connecting until the gateway
answers.

## Bounded rule model

The model follows one Nessa launched at most twice, up to two panel processes
(to show the single instance holds), a launch and the moment that panel is up as two steps, two bundle versions (installed by Nessa
or replaced under a running Nessa), one replay of setup,
one gateway stop, one dropped link while an install is in flight, and the
states sent on the connection. It checks:

- `OnePanel`: at most one panel runs.
- `GatewayByNessa`: only Nessa ever starts the gateway.
- `PanelAfterOffer`: the panel only runs once Nessa has opened setup or setup is done.
- `CheckedPanelIsCurrent`: a panel connected to a running Nessa is the build Nessa came with, also when the app was replaced under a running Nessa.
- `AboveNeedsLink`: the panel is only above setup while Nessa is connected.
- `AboveMatchesSetup`: once the panel has read every state, it is above setup exactly when Nessa's setup is open.
- `PageShowsNessasGateway`: once the panel has read every state, its page shows Nessa's gateway startup, across a Nessa restart too.
- `InstallNeverStranded`: an install the panel asked for is only in flight while Nessa is connected or the grace period runs.
- `RecordedOverShownPanel`: setup records completion only after the panel said it is on screen.

Each rule has a negative control in
`scripts/state-docs/probes/menu-bar-panel-app.mjs` that turns off the mechanism
that holds it and must break it: single instance, a stale panel leaving,
ordered states, clearing on close, the state on connect, the panel never
starting the gateway, one launch at a time, the panel waiting for setup, the panel numbering gateway
startup itself, the grace period after close, waiting for the panel to show,
and the build check. The model checks the design only: window levels, activation policy,
LaunchServices and code signing are outside it. So is a panel
that something else starts while one is starting: Nessa quits and opens again and
does not know the earlier launch, or the panel is opened at login or from Finder.
Two panels can still stay then. The app being replaced on disk during a start is
outside it too. A launched panel that hangs without ending is not
replaced: it has to be quit first.

Quitting Nessa Panel quits only the panel, and quitting Nessa leaves the panel
running. "Stop active agents when quitting" applies when Nessa quits, because
Nessa owns the gateway.
