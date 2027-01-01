# Grant a macOS permission by dragging Nessa into the list

## User intent

When a feature needs a macOS permission that System Settings grants from a
list (Screen & System Audio Recording, Accessibility), Nessa opens the right
privacy list and puts a small card under the Settings window. The card holds a
Nessa pill in a recessed holder and one plain sentence. The person drags the
pill into the list, and a "Drop here" target lights up over the list while they
drag. macOS does the grant itself, including its own Quit & Reopen prompt.
Nessa never gives itself a permission. The one thing it changes is its own
entry that macOS no longer honours, which it clears when the person presses
Allow (PERMGRANT-008).

Saurav (2026-12-19):

- Setup asks only for the permissions Nessa needs today. No Screen Recording or
  Accessibility request is added to setup before a feature needs it. The guide
  is reached from Settings › Privacy when a feature needs one of them.
- Tests never change real macOS permissions. Everything the guide opens or
  reads (System Settings, the probes, the drag, the windows, the Settings rows'
  access port) sits behind a port, and tests and previews use fakes.
- The floating panel shows what it lacks before chatting and opens this guide
  (Saurav, 2026-12-31): [Mac access in the panel](../desktop/panel-access.md).
- macOS only for now (Saurav, 2026-12-19): it has not been tried on Windows or
  Linux, so the Settings rows and the guide exist only on macOS.
- Look: a dark card with a centred near-white chat-bubble pill (the round Nessa
  avatar and "Nessa"), one sentence below it, and no captions or peach accent.
  The whole pill is what follows the cursor.

## Observations and assumptions

- `CGPreflightScreenCaptureAccess` stays false until Nessa relaunches.
  `AXIsProcessTrusted` is live.
- macOS takes a drop of the `.app` file URL on these lists. The drag is an
  `NSDraggingSession` started from a synthesized `LeftMouseDragged` event.
- macOS ties an entry to the app's signature. An app installed under another
  signature is refused while its old entry still shows as on, and dropping the
  app on the list again leaves that entry as it is.
- The microphone's list takes no dropped apps; an app gets in it by asking, once.
- The Settings window's frame is read from `CGWindowListCopyWindowInfo` at
  every refresh of the display while the guide is open: asking for that one
  window is cheap. Listing every window on the Mac and reading the displays are
  not, so those run apart from it, every `WATCH_EVERY` (PERMGRANT-015). A window missing
  for fewer than `LOST_AFTER_MISSES` searches of the same attempt (Stage Manager
  moving it) does not count as lost. The list's area is
  estimated from that frame.
- macOS decides which app a permission is for, and it is Nessa for all of them
  as long as Nessa started Nessa Panel. Screen Recording and the microphone go
  to the app that holds the panel, Nessa.app. Accessibility goes to the
  process responsible for the panel: the Nessa that started it, while that one
  runs, and only when no other process started that Nessa. Read from `tccd`'s log on
  macOS 26.6 (Saurav's Mac, 2026-12-30), and from an experiment there with
  throwaway processes.
- System Settings can lose a drop while it reloads its list, as it does after
  an entry is cleared. macOS then never ends the drag and refuses the next one.
- System Settings takes a second or more to show its window, so a card shown
  before that has to jump when it does.
- Showing a guide window must not bring Nessa forward: under Stage Manager
  that swaps the stage and pushes Settings aside mid-drag.

## Requirements

- **PERMGRANT-001**: Setup asks for no permission that no current feature needs.
  The Settings rows render nothing while none is needed.
  Checked by `permissions.test.ts` ("asks for no permission until a feature needs one") and `permission-grant-rows.test.tsx`.
- **PERMGRANT-002** [model]: In every interleaving of open, drag, drop, probe, settle and close, the guide shown is the latest attempt. A grant needs a probe of that attempt. The target is hot only while dragging over the list. A drop ends only its own drag, and counts as added only when macOS accepts it at a point on the located list (the point macOS reports at the drop): a drop another place accepts (a Finder folder) puts the guide back to waiting. The located list is the one the last watch saw, at most one watch (about 0.4 s when the window just went) old, so a drop just after Settings moves can be counted against its old place; that costs only an "Added…" card that closes, because only the probe ever reports a grant. The card sits on the display that holds the located Settings window. Drop and display placement are also checked by `spec_permgrant_003_a_drop_taken_somewhere_else_rests`, `spec_permgrant_003_the_card_follows_settings_to_another_display` and `a_window_belongs_to_the_display_holding_most_of_it`. The windows and the page always end on the latest guide view: a view is handed to the surface inside the same step that made it with a growing revision, and the windows and the page drop any view older than the last one they drew, so two events racing on different threads cannot leave an older view showing. The model's ShownIsTheLatest covers the hand-off; dropping older revisions on delivery is checked by `spec_permgrant_002_each_view_handed_over_carries_a_newer_revision` and `permission-grant.test.ts` ("hands over only views newer than the last one").
  Model rules: host-permissions-grant-by-dragging#GuideIsLatest, host-permissions-grant-by-dragging#GrantedHasEvidence, host-permissions-grant-by-dragging#HotOnlyWhileDragging, host-permissions-grant-by-dragging#DroppedOnlyFromItsDrop, host-permissions-grant-by-dragging#ShownIsTheLatest
- **PERMGRANT-003**: Pressing and moving the Nessa pill starts a native drag of the app that carries the pill's own picture, grabbed where it was pressed. The target lights only over the list, a drag reports only into its own attempt, and a drag that cannot start gives the pill back.
  A Settings window missing for a moment keeps the card and target where they were, and a tick of an older attempt never counts as a miss for a newer one.
  Checked by the `spec_permgrant_003_*` tests in `src-tauri/src/permission_grant` and `grant-guide.test.tsx`.
- **PERMGRANT-004**: A grant is shown only once the probe sees it for the current attempt. A stale probe or settle never grants a newer guide. A permission already granted opens nothing.
  Checked by the `spec_permgrant_004_*` tests.
- **PERMGRANT-005**: The page receives the guide view in one wire shape that names the permission by its catalog id; the page reads the permission's timing and words from the catalog, not from the wire.
  Checked by the `spec_permgrant_005_*` tests and `permission-grant.test.ts`.
- **PERMGRANT-006**: The feature is macOS only. Off macOS the window wires no access port, so the Settings rows render nothing even in a guide trial build, and the host's open command does nothing.
  Checked by `spec_permgrant_006_off_macos_opening_does_nothing`, `permissions.test.ts` ("offers nothing off macOS") and `permission-grant-rows.test.tsx` ("shows nothing where the host wires no grants").
- **PERMGRANT-007**: Every guided permission comes from one catalog, `protocol/defaults/macos-permissions.json`: its id, the System Settings privacy list it opens, when it takes effect, the native check that reads it, how it is allowed, its name and its granted sentence. The host reads the id, list, check, timing and way of allowing; the page reads the id, timing and words. Adding a permission is one entry, plus one native check only when no existing check fits. The host refuses a duplicate id, a pane that is not a `Privacy_` list an unknown check, timing or way of allowing; the page refuses an entry without its timing or words.
  Checked by the `spec_permgrant_007_*` tests and the catalog tests in `permission-grant.test.ts`.
- **PERMGRANT-008**: When the person presses Allow and macOS says no, Nessa first clears its own entry for that permission, so one left by an earlier install cannot stand in the way. It does so once per permission in each run of the app, and never for a permission macOS says is allowed. Screen Recording switched on by hand reads as refused until the app reopens, so pressing Allow for the first time after that clears it, and the guide asks for the drag. For a permission given by dragging, System Settings is closed before that, so it comes back with a list that is ready for the drop. When clearing fails the guide opens all the same, and the failure is logged. Only Nessa's entry, and one Nessa Panel was given before PERMGRANT-013, are touched, for that one permission. Nessa Panel, the app that asks today, is the only one that clears, so two apps never clear the one entry they share; Full Disk Access is the exception (PERMGRANT-014).
  Checked by the `spec_permgrant_008_*` tests.
- **PERMGRANT-009**: The catalog says how a permission is allowed. One allowed by a prompt closes any open guide and asks through macOS's own prompt; when macOS will not ask again, its list in System Settings opens instead.
  Checked by the `spec_permgrant_009_*` tests.
- **PERMGRANT-010**: A permission that counts only after a relaunch, once dropped onto the list in this run, reads as `after-reopening` until macOS allows it. The host alone keeps this; the pages only read it.
  Checked by `spec_permgrant_010_what_counts_after_reopening_says_so_once_added`.
- **PERMGRANT-011**: Clearing an entry and waiting on macOS's prompt take time. A request that a newer Allow or a close overtook in that time opens no guide, no prompt and no System Settings. A repeated Allow waits for the clearing it overlaps, so a late clearing cannot remove what was just allowed; clearing that takes over 5 s is stopped. Allow answers with the number of the guide it opened, if any, and a page that closes its guide names that number, so it never closes a guide opened after its own. The person's own close ends whatever is open.
  Checked by the `spec_permgrant_011_*` tests.
- **PERMGRANT-012**: When the mouse button is up and macOS has not said for about 0.6 s where the icon landed, the card takes the icon back and the target goes. A drop macOS reports after that still counts. When macOS refuses a new drag because the last one never ended, the guide closes System Settings and opens the list again; until its window is seen, or about 3 s have passed, no other drag starts, and a drop reported in the meantime leaves System Settings open.
  Checked by the `spec_permgrant_012_*` tests.
- **PERMGRANT-013**: Every permission is asked for Nessa, once, whichever of the two apps asks. The card names and hands over the Nessa.app that holds the asking app. Nessa Panel asks for no Accessibility while it does not count as Nessa (Nessa quit, or did not start it), since no entry could help then, and an open card for it closes.
  Checked by the `spec_permgrant_013_*` tests. That Nessa starts the panel is [PANELAPP-012](menu-bar-panel-app.md).
- **PERMGRANT-014**: Full Disk Access is asked for Nessa itself, like every other permission. A program that is already running keeps the answer it started with, so Nessa's own program is started afresh to say whether macOS lets it, at most once a second while the guide is open. That answer is current, so whichever app asks may clear the entry, and clears the one the former app "Nessa Messages" was given too. A build that is no Nessa.app reads `not-applicable`.
  Checked by `spec_permgrant_014_*`, `spec_messages_017_*` and `grant-guide.test.tsx`. How often it is asked and a build that is no app are Mac code that is compiled and read, not tested.
- **PERMGRANT-015**: The guide is quick and moves smoothly (Saurav, 2027-01-01: "it was not fast and smooth as I hoped it would be").
  - The card first shows where it belongs, beside System Settings, and not before that window is there. When System Settings shows no window within about 3 s, the card shows low on the screen.
  - The guide's windows are made when the person presses Allow, before the old entry is cleared, so their pages load meanwhile.
  - The card follows a moving System Settings once at every refresh of the display the card is on, in the same steps as that window and without easing. A refresh reads that one window only. Searching all windows and reading the displays happens apart from it, every `WATCH_EVERY` (50 ms), and the search moves the card only when no refresh came since the last one. Why (Saurav, 2027-01-01, watching stand-in windows: "the box which was following was a bit jittery"): on that Mac, a follower on a 16 ms timer stood still in 79 of 160 frames and jumped up to 90 points behind a window moving 10 points a frame; one moved at each refresh took exactly 10 points a frame, one frame behind. A spring added distance and no smoothness.
  - An open card goes before System Settings is closed for another permission, and stays where it is while System Settings is opened again after a drag that never ended.
  - macOS is asked about the access every `ASK_EVERY` (200 ms), apart from both, so a slow answer never holds the card. On Saurav's Mac (M5, macOS 26.6, 2027-01-01) the Screen Recording answer takes about 10 ms, listing all windows 1.2 ms and reading one window 0.14 ms.
  - Pages hear of a view only when something they draw changed. A new place moves the windows and is not sent to pages.
  - The picture the drag carries is painted when the pill is pressed, before the drag starts.

  Checked by the `spec_permgrant_015_*` tests and `grant-guide.test.tsx`. How smooth it looks is seen only on a Mac.

## Verification

- TLA+: `docs/state/tla/services/host/permissions/PermissionGrantGuide.tla` (1645 states, 6 invariants). Six negative controls are in `scripts/state-docs/probes/permission-grant-guide.mjs`, and all six are caught.
- Look: the `permission-guide` coherence screen (`grant-preview.html`) shows every stage, the drag picture and both target states; `settings-privacy-grants` shows the Settings rows through a fake access port.
- Tried by hand on Saurav's Mac in a trial build (2026-12-19); not tried on Windows or Linux.
