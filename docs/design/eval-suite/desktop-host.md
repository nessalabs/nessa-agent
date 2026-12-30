# The faked desktop host

The one owner is `verification/eval/src/desktop-host.mjs`. Eval stories reach it through `world.window.host` (see [the eval contract](../eval-suite.md)); the old desktop scripts import it through `verification/desktop/scripts/lib/fake-host.mjs` until the last of them is deleted. This page is its contract.

The desktop app's host, faked for a page: what `gateway-states.mjs` and
`gateway-window.mjs` run the real frontend against, so `host.kind` is
native and `main.tsx` composes `hostGateway` over IPC.

A host that can be held in startup: the session storage key that holds it
(`gatewayHost`'s `starting`), and how long it holds the desktop window's
read meanwhile — the real host's own number (`desktop_startup_wait` in
`src-tauri`), from the file both read.

Installed before the page's own scripts, as Tauri installs its IPC. The
endpoint and credential commands answer as the scenario says, and are
counted (the endpoint's asks timed too); every other command waits
forever, as an unanswered host does.

With `notices`, the host also keeps the system's review notices as
`src-tauri/src/review_notices` does: notices are allowed, each
`review_notice_sync` set is diffed against the notices up (posted and
withdrawn are counted), and `window.__fakeHostOpenNotice(sessionId)`
is the person clicking one, sent to the window as the host's event. What
is up is kept in session storage, so a reloaded window must take back
what it no longer waits on, as it must from the real host.

Given `starting` (`STARTING`), while its key is set in session storage the
host is still starting the gateway: the endpoint is answered once the key
is removed, as the real host holds the desktop window's read through a
startup still running (`GatewayReader`), and refused as still starting if
it is still set after `waitMs` — no failure, so the window keeps trying
(each such refusal is counted in `window.__fakeHostStillStarting`). A key
whose value is a number of milliseconds holds that launch's read for that
long instead, so a scenario can outlast the hold without waiting out the
real one. A scenario sets it before a reload and removes it once the
gateway is "up": a launch.

A new channel's pickers answer from `window.__fakeHostPicks`: the next
folder chosen (`folders`, null for a cancel) and the next files or folders
(`resources`, an array per pick), each taken once, in order; a pick with
none queued is a cancel. Each pick is counted in `window.__fakeHostPicked`
with the kind it asked for. The home folder is `window.__fakeHostHome`.
Files dragged onto the window are a step's to send, as the host's
`nessa://paths-dragging`, `nessa://paths-drop-began` and
`nessa://paths-dropped` (`__fakeHostEmit`).

Every window may ask for setup again (`replay_onboarding`, from Settings),
which is counted in `window.__fakeHostReplays`. Given `setup`, the page is
the setup window the real host opens for that ask: the host says it started
(`host_startup`) and that its gateway is up (`gateway_startup`), takes the
reveal, and keeps each handoff's arguments in
`window.__fakeHostSetupFinishes` with whether the setup window was still
on screen (`windowShown`), answering as a handoff that closed setup.
It says there is no linger question (a host with no logind), and answers
where its menu bar icon is (`setup_tray_point`), 80 px in from the page's
top right, counting each ask in `window.__fakeHostTrayAsks`.

Every page's host carries the call pill as `src-tauri/src/call_pill.rs`
does: a desktop page says what its call looks like (`call_pill_set`, null
for no call) and whether a pane shows the call's chat, and while that
page is not in front, or no pane shows the chat, the picture reaches a
pill page (`call.html`) as `nessa://call-pill-picture` and answers its
`call_pill_read`; in front with the chat shown, or with no call, the pill
gets null. A pill
page's `call_pill_press` reaches the desktop page as
`nessa://call-pill-press`. A browser tab cannot lose the front on its
own, so `window.__fakeHostDesktopInFront(false)` says the desktop window
did. The two pages are two tabs here, so this host's two halves talk over
a broadcast channel. Tellings are counted in `window.__fakeHostPill.sets`.

The host also stands in for `src-tauri/src/speech`: its model is ready until a
story says otherwise with `window.__fakeHostSpeechModel(state)`, it takes sound
only under the open attempt's token, and it answers with
`window.__fakeHostSpeech.words`. `verification/eval/desktop/pages/dictation.ts`
holds the steps and gives the page a made-up microphone.
A pill command with other arguments than the real one takes is refused.

Given `panel`, the page is the menu-bar panel: the host says it started and
its gateway is up, as for setup, takes event listeners, answers the
panel's size (`panel_size`) with the page's own, and says setup chose no
agent (`chosen_agent`).

Every page's host zooms a desktop page as `src-tauri/src/desktop_window.rs`
does: `desktop_zoom` takes `zoom`, a finite number greater than 0 and
nothing else, and each zoom taken is kept in `window.__fakeHostZooms`, in
order; anything else is refused. Given `zoomSteps` (the list the real host
reads, `src/host/window-zoom.json`), a zoom that is not one of them is
refused as the real host refuses it. A browser page cannot be zoomed from
a script, so the fake only records: a step that wants the page laid out as
the zoomed webview lays it out narrows the viewport by the zoom itself.

Every page's host keeps installed apps as `src-tauri/src/installed_apps.rs`
does. What the person accepted on the setup sheet (`installed_app_accept`)
is kept in `window.__fakeHostAppConfirms` as `{appId, digest, accepted}`,
refused when it names something the package does not ask for, and granted
when those bytes are placed. The program's own dialog (turning running its
program on from Settings) answers from `window.__fakeHostAppAnswers`, each
taken once, in order, Cancel when none is queued, and is kept there too as
`{appId, localCode: true}`. Placing
a launcher (`installed_app_place`, and `installed_app_open` before it runs
the app) is kept in `window.__fakeHostAppPlaced`; an app opened is running
until `installed_app_stop`, and each open is kept in
`window.__fakeHostAppOpens`. Removing a launcher (`installed_app_remove`)
is refused while the app runs, as the host refuses it, and is kept in
`window.__fakeHostAppRemoved`. Keeping only the gateway's apps
(`installed_app_keep_only`) stops and removes every other launcher, kept in
`window.__fakeHostAppRemoved` too. A dynamic app's credential
(`installed_app_credential`) is kept with its launcher, and each one handed
is kept in `window.__fakeHostAppCredentials`, refused unless the app may run
its own program here; a launcher removed loses it. What an app asks for on
this computer (`desktop` in its manifest, and running its program when it
names a server) is
granted as the host grants it: the bytes the person accepted on the setup
sheet, once placed, are granted only what was accepted for them (an empty
`accepted` grants nothing); other bytes keep what was granted for that
digest, or nothing (`installed_app_grants`).
`installed_app_set_grant` turns one on or off, kept in
`window.__fakeHostAppGrantChanges`; turning on `localCode` takes the next
of `window.__fakeHostAppAnswers` as its dialog's answer, and either way
stops the app, and turning it off drops its credential.
Opening or stopping tells the desktop window
`nessa://installed-apps-changed`. The fake does not verify the bytes or run
an app; the real host does, its unit tests hold the launchers, and the
Linux native smoke runs `nessa-app-host` itself.

The host's refusals are typed, as the real host's `SurfaceCommandError`
reasons (`not-ready`, `still-starting`, `not-provisioned`): the page maps
the reason, and a sentence would be an untyped failure. A review notice
already up keeps the words it was posted with, as the system's does: the
host never posts it again. The page runs `gatewayHost`'s text alone, so
everything it uses, the event names included, lives inside that function.
