# Grant a macOS permission by dragging Nessa into the list

## User intent

When a feature needs a macOS permission that System Settings grants from a
list (Screen & System Audio Recording, Accessibility), Nessa opens the right
privacy list and puts a small card under the Settings window. The card holds a
Nessa pill in a recessed holder and one plain sentence. The person drags the
pill into the list, and a "Drop here" target lights up over the list while they
drag. macOS does the grant itself, including its own Quit & Reopen prompt.
Nessa never changes the permission on its own.

Saurav (2026-12-19):

- Setup asks only for the permissions Nessa needs today. No Screen Recording or
  Accessibility request is added to setup before a feature needs it. The guide
  is reached from Settings › Privacy when a feature needs one of them.
- Tests never change real macOS permissions. Everything is checked against
  mocks.
- Look: a dark card with a centred near-white chat-bubble pill (the round Nessa
  avatar and "Nessa"), one sentence below it, and no captions or peach accent.
  The whole pill is what follows the cursor.

## Observations and assumptions

- `CGPreflightScreenCaptureAccess` stays false until Nessa relaunches.
  `AXIsProcessTrusted` is live.
- macOS takes a drop of the `.app` file URL on these lists. The drag is an
  `NSDraggingSession` started from a synthesized `LeftMouseDragged` event.
- The Settings window's frame is read from `CGWindowListCopyWindowInfo` every
  33 ms while the guide is open, and a window missing for under about 0.4 s
  (Stage Manager moving it) does not count as lost. The list's area is
  estimated from that frame.
- Showing a guide window must not bring Nessa forward: under Stage Manager
  that swaps the stage and pushes Settings aside mid-drag.

## Requirements

- **PERMGRANT-001**: Setup asks for no permission that no current feature needs.
  The Settings rows render nothing while none is needed.
  Checked by `permissions.test.ts` ("asks for no permission until a feature needs one") and `permission-grant-rows.test.tsx`.
- **PERMGRANT-002** [model]: In every interleaving of open, drag, drop, probe, settle and close, the guide shown is the latest attempt. A grant needs a probe of that attempt. The target is hot only while dragging over the list. A drop ends only its own drag.
  Model rules: host-permissions-grant-by-dragging#GuideIsLatest, host-permissions-grant-by-dragging#GrantedHasEvidence, host-permissions-grant-by-dragging#HotOnlyWhileDragging, host-permissions-grant-by-dragging#DroppedOnlyFromItsDrop
- **PERMGRANT-003**: Pressing and moving the Nessa pill starts a native drag of the app that carries the pill's own picture, grabbed where it was pressed. The target lights only over the list, a drag reports only into its own attempt, and a drag that cannot start gives the pill back.
  A Settings window missing for a moment keeps the card and target where they were.
  Checked by the `spec_permgrant_003_*` tests in `src-tauri/src/permission_grant` and `grant-guide.test.tsx`.
- **PERMGRANT-004**: A grant is shown only once the probe sees it for the current attempt. A stale probe or settle never grants a newer guide. A permission already granted opens nothing.
  Checked by the `spec_permgrant_004_*` tests.
- **PERMGRANT-005**: The page receives the guide view and permission names in one wire shape.
  Checked by the `spec_permgrant_005_*` tests and `permission-grant.test.ts`.
- **PERMGRANT-006**: Off macOS, opening the guide does nothing and the rows show nothing.
  Checked by `spec_permgrant_006_off_macos_opening_does_nothing`.
- **PERMGRANT-007**: Every guided permission comes from one catalog, `protocol/defaults/macos-permissions.json`: its id, the System Settings privacy list it opens, when it takes effect, the native check that reads it, its name and its granted sentence. The host and the page both read that file, so adding a permission is one entry, plus one native check only when no existing check fits. A duplicate id, a pane that is not a `Privacy_` list or an unknown check or timing is refused.
  Checked by the `spec_permgrant_007_*` tests and the catalog tests in `permission-grant.test.ts`.

## Verification

- TLA+: `docs/state/tla/services/host/permissions/PermissionGrantGuide.tla` (1414 states, 5 invariants). Four negative controls are in `scripts/state-docs/probes/permission-grant-guide.mjs`, and all four are caught.
- Look: the `permission-guide` coherence screen (`grant-preview.html`) shows every stage, the drag picture and both target states.
- No PR for this work (Saurav). It is not checked on a real Mac yet.
