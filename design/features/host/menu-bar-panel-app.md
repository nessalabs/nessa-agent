# Nessa and Nessa Panel as two apps in one download

## User intent

Saurav, 2026-12-19: "The current Nessa dev build has no Dock icon. I'd like the
floating panel to be a menu-bar-only app, separate from Nessa; Nessa should be
its own app with a Dock icon." Then: "the floating panel shouldn't have a dock
icon, but just be a menu bar icon, and the main app would be the Nessa app that
we have", and "these should all be the just one DMG."

Nessa is a regular app with a Dock icon from launch to quit. Nessa Panel is a
separate process with no Dock icon that owns the menu-bar item, the floating
panel and the summon shortcut. On macOS it ships inside Nessa.app, so one DMG
installs both. The
[state page](../../../docs/state/services/host/startup/menu-bar-panel-app.md)
owns the chart and the TLA+ model.

## Observations and assumptions

- Nessa and Nessa Panel are two binaries of the `nessa-app` crate. Each is a
  single instance keyed by its own identifier (`so.nessa.app`,
  `so.nessa.app.panel`), and both read their files under Nessa's identifier.
- The two processes talk over one loopback connection: the panel listens and
  publishes its port and a token in Nessa's private config folder, and Nessa
  connects. Launching the other's executable only starts it.
- Window levels, activation policy, LaunchServices and code signing are checked
  by the macOS bundle verification and on a Mac, not by the model.

## Requirements

- **PANELAPP-001** [model]: Across every interleaving of launches, quits, crashes, updates, setup replays and gateway stops, at most one panel runs, only Nessa starts the gateway, the panel runs only once Nessa has opened setup, a connected panel is the build Nessa came with, the panel is above setup only while Nessa is connected and, once caught up, exactly when setup is open, the panel's page shows Nessa's gateway startup across a Nessa restart, an install the panel asked for is never left in flight without Nessa, and setup records completion only after the panel said it is on screen.
  Model rules: host-startup-menu-bar-panel-app#OnePanel, host-startup-menu-bar-panel-app#GatewayByNessa, host-startup-menu-bar-panel-app#PanelAfterOffer, host-startup-menu-bar-panel-app#CheckedPanelIsCurrent, host-startup-menu-bar-panel-app#AboveNeedsLink, host-startup-menu-bar-panel-app#AboveMatchesSetup, host-startup-menu-bar-panel-app#PageShowsNessasGateway, host-startup-menu-bar-panel-app#InstallNeverStranded, host-startup-menu-bar-panel-app#RecordedOverShownPanel
- **PANELAPP-002**: A message on the link is read only by the app it is for and arrives whole and in order; the panel admits only Nessa's token, links only the Nessa that came with its own build, whatever the version numbers say, leaves when the build on disk is another one or, in a development build, when Nessa uses another gateway home, and does not link a Nessa from before the app was replaced; only the panel takes an argument, the one Nessa launches it with.
  Check: `cargo test -p nessa-app app_link`.
- **PANELAPP-003**: A bundled Nessa starts only the helper inside its own bundle, a bundled helper reaches only the Nessa that holds it, and a bare build starts its sibling binary.
  Check: `cargo test -p nessa-app app_link`.
- **PANELAPP-004**: Both apps keep their settings and shortcuts under Nessa's identifier, and a settings update reads and writes inside one exclusive turn that the other process waits for.
  Check: `cargo test -p nessa-app -- both_apps_keep_their_files every_update_reads_and_writes a_second_writer_waits`.
- **PANELAPP-005**: On macOS closing the desktop window only hides it, and elsewhere it quits Nessa and leaves the panel running.
  Check: `cargo test -p nessa-app closing`.
- **PANELAPP-006**: The macOS app carries `Contents/Library/LoginItems/Nessa Panel.app` with `LSUIElement` and its own identifier, built for the target Tauri builds and signed before Nessa.app is.
  Check: `node --test scripts/desktop/panel-bundle.test.mjs scripts/desktop/verify-macos-bundle.test.mjs scripts/desktop/config.test.mjs`, and `verify-macos-bundle.mjs` on every macOS build.
- **PANELAPP-007**: The panel's Open Nessa app asks the host to open Nessa.
  Covered by MENUPNL-001 (`verification/eval/desktop/stories/menu-panel.ts`).
- **PANELAPP-009**: Setup's flight aims at the tray icon the panel reports, and at no point when the panel reports none.
  Check: `cargo test -p nessa-app tray`.
- **PANELAPP-008**: The panel's copy of Nessa's state takes no state before the link is up, numbers gateway startup itself so a restarted Nessa is never older, announces each change once, falls back to "not connected" when Nessa goes, announces each setup Nessa records once, and reports a lost install once, when another run of Nessa links on the same build or none comes back, but not when the same run reconnects.
  Check: `cargo test -p nessa-app app_link::replica`.
- **PANELAPP-010**: An install the panel asks for names the release it offered, and Nessa installs only that release: when it holds another, it refuses, keeps its own offer and downloads nothing.
  Check: `cargo test -p nessa-app updater::tests::an_install_asked_for_another_release_is_refused_and_keeps_the_offer`.
- **PANELAPP-011**: Nessa launches Nessa Panel only when the panel it launched before is no longer running, so a slow start is waited for and a panel that ended is launched again.
  Check: `cargo test -p nessa-app -- a_panel_that_is_slow_to_start_is_launched_once a_launched_panel_that_ended_is_launched_again a_launched_app_is_running_until_its_process_ends`. The interleaving is `OnePanel` in PANELAPP-001.
- **PANELAPP-012**: On macOS a panel that this run of Nessa did not start asks Nessa to start it again, because only then does macOS count the panel's access as Nessa's. It does so once nothing would be lost: the page holds no words not sent, failed message, edit or answer on its way, and no question asked by holding the keys is open. While the app on disk is another build, Nessa lets the panel stay. A new panel that does not start is tried three times. It shows itself again when it was on screen. A panel that wants to reopen asks Nessa the same way. If Nessa goes away before it answers, the panel starts itself again. Both apps log who asked and why.
  Required scenarios: words-not-sent-are-kept
  Model rules: host-startup-menu-bar-panel-app#PanelCountsAsNessa
  Check: `cargo test -p nessa-app panelapp_012`, `held-work.test.ts` and `panel-use.test.ts`.
- **PANELAPP-013**: A Nessa in a bundle is started and restarted through macOS (`open`), which passes its environment on. When macOS would not count what Nessa starts as Nessa's, because another process started it, Nessa opens itself again that way once, unless it runs in a terminal. When macOS does not open it, that is logged with what macOS said.
  Check: `cargo test -p nessa-app panelapp_013`.
- **PANELAPP-014**: On macOS the panel tells the system that it has no place in the Dock before it starts running, so the Dock never lists it, and its window takes the first click on it even while another window is in use. When the panel starts it leaves the window in use in front.
  Check: `one-icon`, `startup` and `access-drag` of the [Mac walk](../tooling/mac-app-walk.md).
- **PANELAPP-015**: Nessa keeps how the panel it started ended and writes it to the log. A panel that crashed is started again after 1, 5 and then 30 seconds, three times within ten minutes; after that it waits for the person to ask for the panel or for Nessa to start. A crash is a signal nobody sends to end an app, or a fault the program stopped on. A panel that left by itself, was quit, or was ended from outside stays away. It comes back in the menu bar and does not open itself, also on Linux, where a panel otherwise opens as it starts. A panel that crashes while it starts is not started again within the same try. A restart that waits is dropped when another panel was started or linked meanwhile, or when the app on disk was replaced.
  Check: `cargo test -p nessa-app panelapp_015`.
- **PANELAPP-016**: When the panel cannot take a connection, it writes that once, waits a little longer each time up to five seconds, and takes the next one, so Nessa can still reach it.
  Check: `cargo test -p nessa-app panelapp_016`.

## Plan

- [x] `model` TLA+ model with a negative control for each rule.
- [x] `roles` One crate, two entry points; `roles.rs` says what each starts.
- [x] `link` One loopback connection between the apps (`roles/nessa_side.rs`, `roles/panel_side.rs`), the messages and hello in `app_link`, and the process adapter that launches the other app.
- [x] `commands` Each role registers only its own commands and composes only what it owns: the gateway, the updater plugin and the browser profile are Nessa's.
- [x] `files` Shared config directory and a cross-process settings lock.
- [x] `bundle` Assemble and sign the helper in `prepare.mjs`; verify it in the bundle check; build it before `pnpm app`.

## Adversarial review

Review round 1 found the first design, where every signal was a fresh launch of
the other app's executable, leaking process-local facts: update notices,
progress and failures were emitted to a window in the other process, setup's
"recorded" event never reached the panel, the panel's above-setup flag stayed
on when Nessa crashed, and two quick launches could arrive out of order. The
structural cause was treating the process boundary as a set of one-shot
commands. It is now one ordered connection with a snapshot on connect and a
reset on close, and the model checks ordering, the reset and the snapshot.

Review round 2 found that design still sent Nessa's facts as queued events
and treated a delivered message as done: an "above setup" event could arrive
after the snapshot, the snapshot could race the new connection, the panel
page's gateway startup commands had no owner in the panel, the update offer
never cleared, an install was stuck if Nessa died, and setup's finish counted
a written message as the panel being on screen. The structural cause was
replicating Nessa's state as a stream of deltas. Nessa now sends its whole
state, read under the connection lock, on connect and on every change; the
panel keeps one copy (`app_link/replica.rs`) that every panel reader uses, and
the two real asks, showing for setup and installing, have answers. The model
adds the page's gateway startup across a restart, the install grace period and
the show answer.

Review round 3 found no blocking issue but six facts still read in the wrong
process or sent as one-off events: the tray position looked up in Nessa,
setup "on screen" set when its hidden window was built, "setup recorded" as a
droppable event, the panel's error screen calling Nessa-only commands, a
version check against the disk rather than against Nessa, and a panel left
unlinked after it restarted while Nessa ran. The structural cause was moving
the one-process app over call by call without listing the facts each process
reads. The fix listed them: every fact crossing the boundary is either in
Nessa's state or an ask with an answer (`PanelAsk`, `PanelAnswer`), Nessa
looks for a restarted panel, the hello carries Nessa's version, and the
leftover reads of the other process's windows were deleted. Building the
review-notice, installed-apps and SSH-hosts services in the panel was kept:
they register no commands there and do nothing visible.

Review round 4 found nothing blocking and no second owner. Its follow-ups
were fixed: an answer goes back only on the connection its ask came in on,
the install grace timer belongs to the close that started it, setup counts as
on screen only once its window showed, and the version check now keeps an old
panel linked to the old Nessa it matches after the app is replaced on disk,
instead of sending it away with nothing to replace it. The model adds a link
that drops while Nessa runs and an install tied to the run of Nessa that took
it. Kept: a replaced connection is closed by dropping its outbox, which ends
its writer and so the socket; the tray rectangle is converted with the
panel's scale, which the window server already reports in physical pixels on
macOS.

Codex's review of the first published head found two more. Provider
sign-in now runs in the panel, which is its own signed app, so the panel's
Info.plist declares why it asks to automate Terminal and the bundle check reads
the helper's effective declarations as well as Nessa's. And both link
coordinators reached the disk and the socket directly and found their own
process through `AppHandle`, so their retry, relaunch, handshake and drop
paths could not run against substitutes. The cause was the same in both
places: the coordinator owned the outside effects instead of being handed
them. Each now takes `LinkPorts` (launcher, link files, network) and a host
port for what it does in its own app (`NessaHost`, `PanelHost`); the real
adapters are built where the app is composed, and `roles/link_tests.rs` runs
both coordinators against each other and against a scripted peer. Authority review round 5 found no second
owner; its follow-ups were fixed: a missing link folder is reported by the
port and stops Nessa before it launches anything, and the tests cover a late
answer from an earlier connection, a failed install that is not later reported
lost, and watching that stops with the link.

CodeRabbit's review of the same head found more, in three groups. Where the
helper lives had two owners, the build scripts and the lookup: `pnpm app
--target` built the helper elsewhere, packaging read a fixed staging path that
`CARGO_TARGET_DIR` moved, and nothing checked the Linux package carries
`nessa-panel` (Tauri ships every binary of the crate beside Nessa there, as it
does `nessa-app-host`). The dev run now passes the target, packaging is given
the effective staging path, and the `.deb` check requires the helper. The
panel's copy of Nessa's state still lost facts across a reconnect: the setup
count is now remembered per run of Nessa, an install that ended while unlinked
is read from the first state after the same Nessa returns (`installing` in
`NessaState`), transitions and their publication are one turn, and a newer
offer replaces a failed one on the page. The handshake sent the token before
the listener proved anything; both sides now prove the token over the other's
nonce instead. Also fixed: a state longer than a line drops its notes instead
of breaking the link, a lookup of a running panel keeps its one-second
deadline through the handshake, and a settings update repairs a shared-read
folder before taking its turn. Kept: a retried gateway start reports only
through Nessa's state, as decided in round 4, and a direct debug launch no
longer shows the panel by itself, because the panel is now summoned like the
release build. The install-ended rule is pinned by the replica's transition
tests and the link tests, not the model, which does not model a failed
install. Codex then found the panel had lost the shared app menu, so ⌘W
reached AppKit's default Close Window and hid the panel instead of closing a
tab; both apps now install the same menu, whose Close Tab forwards to the
page.

CodeRabbit's summary of that head raised two more. A retry kept on the page
after Nessa was replaced asked for "the pending update" and could install a
release the person never saw; the ask now names the version on screen and
Nessa, which owns the offer, refuses any other (PANELAPP-010); the page keeps the latest offer or withdrawal in every stage and a failed install falls back to that offer when it is another release not turned down this launch, so a newer release replaces the failed tab. Codex found that an asynchronous re-read of the offer could bring back a withdrawn one; the page now follows the offer events in order and its catch-up read is dropped when an offer event overtook it. Codex also found the panel looked for the shared runtime in the helper's own resources, which hold only its icon, so the panel's vault could not start; its own folder also lacked `nessa-app-host`, and on Linux Tauri named its resource folder after the panel. Where Nessa's files are now has one owner, `app_link::NessaPlace`, made once from the running executable and Nessa's product name (tests `the_helper_reads_shared_resources_from_the_enclosing_app`, `both_roles_find_the_folder_that_holds_nessa`, `product_name_follows_the_effective_tauri_config`). CodeRabbit's next pass found the macOS launch refusal still named the executable variable the setup closure no longer had (macOS code does not compile in the Linux checks; the Mac CI build does), a late update message from an old connection checked its connection outside the turn that acted on it (now one turn, as state already was), and `pnpm app --release` built a debug helper (the release choice is forwarded). A retried gateway start still reports only through Nessa's state, as decided in round 4. Codex then found the panel also started the in-app browser's agent bridge, taking over Nessa's socket. That was the third finding of one kind, a startup step written for one process now run by both and gated case by case, so the process-wide duties (gateway, updater, browser profile, browser bridge, installed apps) are now named once in `app_link::Duty`, owned by Nessa, and each step asks `role.owns(duty)` (test `process_wide_duties_belong_to_nessa_and_never_to_the_panel`). The version is checked by the unit test, not the model. A panel from one
installation accepts a same-version Nessa from another: kept, because both run
the same code, and accepting only its own installation would make two running
copies take turns telling each other's panel to leave.

Keeping one process and switching it to a regular app was rejected: summoning
the panel then activates the app and pulls the desktop window forward.

A bundled app falling back to a bare sibling binary was removed: Tauri also
copies `nessa-panel` into `Contents/MacOS`, and that copy has Nessa's
Info.plist, so starting it would run a panel under Nessa's identifier.

## Verification

- Model rules checked by the state-models job's negative controls in `scripts/state-docs/probes/menu-bar-panel-app.mjs`.
- Link coordinator tests with substitute ports in `src-tauri/src/roles/link_tests.rs`, and adapter tests in `src-tauri/src/app_link/ending.rs`, `src-tauri/src/app_link/infrastructure/process.rs`, `src-tauri/src/app_link/infrastructure/socket.rs` and `src-tauri/src/app_link/infrastructure/disk.rs`.
- Rust tests in `src-tauri/tests/app_link/app_link.rs`, `src-tauri/src/desktop_window.rs`, `src-tauri/src/settings.rs` and `src-tauri/src/settings/storage.rs`.
- Script tests in `scripts/desktop/panel-bundle.test.mjs`, `scripts/desktop/verify-macos-bundle.test.mjs` and `scripts/desktop/config.test.mjs`.
