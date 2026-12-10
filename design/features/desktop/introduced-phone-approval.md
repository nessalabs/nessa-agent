# Allow a phone introduced through Nessa Cloud

## User intent

A person signed in to Nessa Cloud on this Mac and on an iPhone sets up the
iPhone without typing a pairing code (#2111). The phone asks to pair; the Mac
shows it at once in Places › Devices as a phone tile that wants to connect,
drawn first. Selecting it opens one confirmation dialog that names the phone,
says what allowing it grants, and shows the short fingerprint to compare with
the one on the iPhone. Allow pairs exactly the key the phone claimed, and the
phone then appears as a linked device; Decline refuses it. Settings › Linked
devices shows the same request as a Review row that opens the same dialog, and
Settings › Accounts › Nessa Cloud says whether a signed-in iPhone can find this
Mac. Updates are live: no manual refresh.

Sources:

- [ADR 2111, account-introduced phone pairing](../../../docs/adr/todo/2111-account-introduced-phone-pairing.md)
- [Linked devices state](../../../docs/state/services/desktop/workspace/linked-devices.md)
- `nessa-cloud/docs/device-directory-spec.md` §2, §5.5–5.6 and §7

## Requirements

- **NINTRO-001**: A phone introduced through Nessa Cloud and still waiting for the owner (`pairing.waiting`, or `pairing.pending` with `introduction` in phase `claimed`) is drawn first in the Devices list as a phone tile with its name, the attention dot and "Wants to connect", from the gateway's pushed snapshot without a read; a pending enrollment that is not such an introduction is not a tile.
  Required scenarios: tile-appears-from-waiting-event, non-introduced-pending-not-a-tile
- **NINTRO-002**: Allow approves exactly the key the phone claimed, through Settings' pairing gateway (`pairing.approve`); the dialog closes and the list reads again, so the tile goes and the phone is listed as linked.
  Required scenarios: allow-approves-claimed-key
- **NINTRO-003**: Decline denies the request (`pairing.deny`), and the tile goes.
  Required scenarios: decline-denies
- **NINTRO-004**: Once the request's deadline has passed on the window's injected clock, the dialog says "This request expired. Ask the iPhone to try again." and offers no Allow; a refused Allow or Decline is said with the existing pairing sentence table (`noticeText`), never a wire code.
  Required scenarios: expired-offers-no-allow, failure-maps-through-sentence-table
- **NINTRO-005**: The short fingerprint the dialog shows is the first 16 hex characters of the device key fingerprint, upper case, in four groups of four, matching the frozen vector in `protocol/fixtures/nessa-cloud-devices-vectors.json`.
  Required scenarios: short-fingerprint-vector
- **NINTRO-006**: The Nessa Cloud row says one line for the directory state, from a total table keyed by reason: listed, "Your signed-in iPhone can find this Mac."; linking off or no relay, "Turn on Native linking so your iPhone can find this Mac."; failed, "Couldn’t list this Mac. Nessa will try again."; nothing while pending or when the gateway says nothing.
  Required scenarios: nessa-cloud-directory-line
- **NINTRO-007**: A notice "“{deviceName}” wants to use this Mac" is shown once for each request not seen before; a later snapshot that still holds it shows none.
  Required scenarios: notice-only-for-new-requests
- **NINTRO-008**: Settings › Linked devices shows a waiting introduced phone as a Review row, not an inline Approve, and Review opens the same Allow dialog, whose Allow approves the claimed key.
  Required scenarios: linked-devices-review-row

## Plan

- [x] `client` Read `introduction` on every owner status, check the `pairing.waiting` payload against the schema, and hand a late subscriber the latest snapshot as `permission.reviewWaiting` is.
- [x] `desktop` `devices-gateway.ts` reads introduced phones, allows and declines through the linked-devices gateway, and is the one reader of `pairing.waiting` (`scripts/architecture/stream-owners.mjs`).
- [x] `desktop` The phone tile, the shared Allow dialog, the Linked devices Review row and the Nessa Cloud directory line.
- [ ] `host` The desktop app's own notice for a phone. The host's notice center (`src-tauri/src/review_notices`) shows only waiting reviews and opens a conversation on a click; a phone's notice needs a notice kind there that opens Devices. Until then the notice is the browser's, where the webview has notifications.
- [ ] `eval` An eval story driving the tile and dialog against a scripted gateway, once the gateway pushes `pairing.waiting`.

## Verification

- Vitest `[NINTRO-001|test|tile-appears-from-waiting-event]`, `[NINTRO-002|test|allow-approves-claimed-key]`, `[NINTRO-003|test|decline-denies]`, `[NINTRO-004|test|expired-offers-no-allow]` and `[NINTRO-004|test|failure-maps-through-sentence-table]` in `src/desktop/devices/ui/introduced-phones.test.tsx`.
- Vitest `[NINTRO-001|test|non-introduced-pending-not-a-tile]` in `src/desktop/devices/adapters/introduced-phones.test.ts`.
- Vitest `[NINTRO-002|test|allow-approves-claimed-key]` and `[NINTRO-003|test|decline-denies]` in `src/desktop/devices/adapters/devices-gateway.test.ts`.
- Vitest `[NINTRO-005|test|short-fingerprint-vector]` in `src/desktop/settings/model/device-key.test.ts`.
- Vitest `[NINTRO-006|test|nessa-cloud-directory-line]` in `src/desktop/settings/ui/nessa-cloud-row.test.tsx`.
- Vitest `[NINTRO-007|test|notice-only-for-new-requests]` in `src/desktop/devices/adapters/phone-notices.test.ts`.
- Vitest `[NINTRO-008|test|linked-devices-review-row]` in `src/desktop/settings/ui/linked-devices-tab.test.tsx`.
- Screenshots of the tile, the dialog (idle, allowing, expired, failed), the Review row and the Nessa Cloud line, taken in WebKit and Chromium from `devices-preview.html` and `settings-preview.html?view=accounts&directory=…`: `verification/eval/desktop/evidence/introduced-phone-approval/`.
