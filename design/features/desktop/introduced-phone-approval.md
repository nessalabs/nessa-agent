# Allow a phone introduced through Nessa Cloud

## User intent

A person signed in to Nessa Cloud on this Mac and on an iPhone sets up the
iPhone without typing a pairing code (#2111). The phone asks to pair; the Mac
shows it at once in Places › Devices and in Settings › Devices as a phone tile
that wants to connect, drawn first. Selecting it opens one confirmation dialog that names the phone,
says what allowing it grants, and shows the short fingerprint to compare with
the one on the iPhone. Allow pairs exactly the key the phone claimed, and the
phone then appears as a linked device; Decline refuses it. Settings ›
Devices › Phones shows the same request as a Review row that opens the same dialog, and
Settings › Accounts › Nessa Cloud says whether a signed-in iPhone can find this
Mac. Wherever the person is in the window, a notice says the phone wants to
connect, and its Review opens the same dialog; Places › Devices carries a
count while a phone waits. Updates are live: no manual refresh.

Sources:

- [ADR 2111, account-introduced phone pairing](../../../docs/adr/todo/2111-account-introduced-phone-pairing.md)
- [Linked devices state](../../../docs/state/services/desktop/workspace/linked-devices.md)
- [Nessa Cloud devices](../gateway/nessa-cloud-devices.md)

## Requirements

- **NINTRO-001**: A phone introduced through Nessa Cloud and still waiting for the owner (`introduction` in phase `claimed`) is drawn first on Places › Devices and in Settings › Devices as a phone tile with its name, the attention dot and "Wants to connect", from the gateway's pushed `pairings.waitingChanged` snapshot and from nothing else: the page's reads of its devices leave these phones as they are. A pending enrollment that is not such an introduction is not a tile.
  Required scenarios: tile-appears-from-waiting-event, non-introduced-pending-not-a-tile, a-read-leaves-the-pushed-phones
- **NINTRO-002**: Allow approves exactly the key the phone claimed, through Settings' pairing gateway (`pairings.approve`); the dialog closes, the gateway's next snapshot takes the tile away, and the list reads again, so the phone is listed as linked.
  Required scenarios: allow-approves-claimed-key
- **NINTRO-003**: Decline denies the request (`pairings.deny`), and the tile goes.
  Required scenarios: decline-denies
- **NINTRO-004**: Once the request's deadline has passed on the window's injected clock, the dialog says "This request expired. Ask the iPhone to try again." and offers no Allow; a refused Allow or Decline is said with the existing pairing sentence table (`noticeText`), never a wire code.
  Required scenarios: expired-offers-no-allow, failure-maps-through-sentence-table
- **NINTRO-005**: The short fingerprint the dialog shows is the first 16 hex characters of the device key fingerprint, upper case, in four groups of four, matching the frozen vector in `protocol/fixtures/device-fingerprint-vectors.json`.
  Required scenarios: short-fingerprint-vector
- **NINTRO-006**: The Nessa Cloud row says one line for the directory state, from a total table keyed by reason: listed, nothing (the normal case needs no words); linking off or no relay, "Turn on Native linking so your iPhone can find this Mac."; failed, "Couldn’t list this Mac. Nessa will try again."; nothing while pending or when the gateway says nothing.
  Required scenarios: nessa-cloud-directory-line
- **NINTRO-007**: A notice "“{deviceName}” wants to use this Mac" is shown once for each request not seen before; a later snapshot that still holds it shows none.
  Required scenarios: notice-only-for-new-requests
- **NINTRO-008**: Settings › Devices › Phones shows a waiting introduced phone as a Review row, not an inline Approve, and Review opens the same Allow dialog, whose Allow approves the claimed key.
  Required scenarios: linked-devices-review-row
- **NINTRO-009**: A request not seen before is said inside the window, over whatever page is in front (Settings and Decisions too), as a notice "“{deviceName}” wants to connect" with **Review**, which opens the same Allow dialog for that phone with its fingerprint, and Dismiss. The notice goes once the request is allowed or declined, its deadline passes on the window's injected clock, it is dismissed, or the gateway's snapshot no longer holds it; a dismissed request is not said again, also when the window was covered in between, by connecting. The notice hears the same `pairings.waitingChanged` snapshots as the Devices page, fanned out from `devices-gateway.ts`'s one subscription, and the browser's notification is unchanged.
  Required scenarios: notice-opens-review, notice-goes-when-closed, dismissed-stays-dismissed-after-reconnecting
- **NINTRO-010**: While any phone's request is still open, Places › Devices carries a count in the needs tone ("1 phone wants to connect" to a screen reader), and nessa's mark carries an attention dot while Tasks shows; neither shows once none is waiting.
  Required scenarios: devices-row-badge
- **NINTRO-011**: The Allow dialog offers "Always allow my devices", off at first. Pressing Allow approves this phone first and then saves `always`; a phone that was not allowed, or was declined, saves nothing. When the phone is allowed and the choice can't be saved, the dialog says so and offers only Close, also when that was the last phone waiting.
  Required scenarios: always-allow-is-saved-after-the-phone-is-allowed, a-refused-phone-saves-no-choice, a-choice-that-was-not-saved-is-said, an-unsaved-choice-stays-said-on-the-devices-page
- **NINTRO-012**: While linking is on, Settings › Devices holds the same choice as a switch under the devices, read again when the connection returns, after the dialog there saved it, and on every poll. A read asked before a save is answered changes nothing; one asked after it counts. A refused change goes back and says why, and so does a choice that cannot be read.
  Required scenarios: the-account-choice-is-read-and-saved, a-refused-account-choice-goes-back, a-choice-that-cannot-be-read-says-why, a-choice-saved-by-the-dialog-is-read-again, a-read-from-before-a-save-changes-nothing, a-read-right-after-a-save-counts, while-linking-is-off-there-is-no-account-choice

## Design notes

- `model/introduced-phones.ts` holds the window's words for a waiting phone and what the Allow dialog says; `adapters/introduced-phones.ts` reads `pairings.waitingChanged` into it, total over the owner status, so a record that is not a waiting introduction (a code pairing, one already allowed or ended, or one missing its claimed key) is none.
- `adapters/devices-gateway.ts` is the window's one reader of `pairings.waitingChanged` (`scripts/architecture/stream-owners.mjs`). Its one subscription fans each snapshot out to the Devices page, the window's notice and the sidebar's count, and hands the latest snapshot to a listener that subscribes late. Allow and Decline go through Settings' pairing gateway, the one owner of `pairings.approve`, `pairings.deny` and their refusal sentences.
- `ui/allow-phone-dialog.tsx` is the one Allow dialog; the Devices tile and Settings › Devices › Phones' Review row both open it with their gateway's Allow and Decline. A request in flight is shown until it is answered; after that the window's clock decides whether it has expired.
- `adapters/phone-notices.ts` announces each request the first time it is seen. The browser notification is shown only when permission is already granted; like review notices it never asks. The host's system notices (`src-tauri/src/review_notices`) show only waiting reviews, so a phone's system notice appears only where the webview has notifications of its own, the browser preview.
- The window's notice layer (`ui/phone-request-notices.css`) sits at the window's top end under the title bar, above every page including Settings (z-index 1000) and below the splash that covers a window still connecting (1090). It stays mounted while the window is covered and only draws nothing then, because it holds which requests were dismissed. The layer takes no pointer; only its cards and the Allow dialog opened from a card do, and that dialog is portalled into the layer so it stands over Settings too.
- `ui/waiting-phones.ts` counts the latest pushed snapshot less the requests past their deadline on the window's clock; `workspace/adapters/open-place.ts` is the window event a notice's click uses to ask the sidebar to show Devices.

## Plan

- [x] `client` Read `introduction` on every owner status, check the `pairings.waitingChanged` payload against the schema, and hand a late subscriber the latest snapshot as `reviews.waitingChanged` is.
- [x] `desktop` `devices-gateway.ts` reads introduced phones, allows and declines through the linked-devices gateway, and is the one reader of `pairings.waitingChanged` (`scripts/architecture/stream-owners.mjs`).
- [x] `desktop` The phone tile, the shared Allow dialog, the Linked devices Review row and the Nessa Cloud directory line.
- [x] `desktop` The window's own notice for a new request, over every page, whose Review opens the Allow dialog (`devices/ui/phone-request-notices.tsx`), and the Devices row's count and the mark's dot while a phone waits.
- [x] `desktop` One source for the waiting phones, and dismissed requests that stay dismissed over a reconnect (#2159).
- [ ] `host` A system notice for a phone while the window is in the background (#3014). The host's notice center (`src-tauri/src/review_notices`) shows only waiting reviews and opens a conversation on a click; a phone's notice needs a notice kind there that opens Devices. Until then the system notice is the browser's, where the webview has notifications.
- [ ] `eval` An eval story driving the tile and dialog against a scripted gateway, once the gateway pushes `pairings.waitingChanged`.

## Verification

- Vitest `[NINTRO-001|test|tile-appears-from-waiting-event]`, `[NINTRO-002|test|allow-approves-claimed-key]`, `[NINTRO-003|test|decline-denies]`, `[NINTRO-004|test|expired-offers-no-allow]` and `[NINTRO-004|test|failure-maps-through-sentence-table]` in `src/desktop/devices/ui/introduced-phones.test.tsx`.
- Vitest `[NINTRO-001|test|non-introduced-pending-not-a-tile]` in `src/desktop/devices/adapters/introduced-phones.test.ts`.
- Vitest `[NINTRO-001|test|a-read-leaves-the-pushed-phones]` in `src/desktop/devices/ui/devices-view.test.tsx`.
- Vitest `[NINTRO-002|test|allow-approves-claimed-key]` and `[NINTRO-003|test|decline-denies]` in `src/desktop/devices/adapters/devices-gateway.test.ts`.
- Vitest `[NINTRO-005|test|short-fingerprint-vector]` in `src/desktop/settings/model/device-key.test.ts`.
- Vitest `[NINTRO-006|test|nessa-cloud-directory-line]` in `src/desktop/settings/ui/nessa-cloud-row.test.tsx`.
- Vitest `[NINTRO-007|test|notice-only-for-new-requests]` in `src/desktop/devices/adapters/phone-notices.test.ts`.
- Vitest `[NINTRO-008|test|linked-devices-review-row]` in `src/desktop/settings/ui/linked-devices-tab.test.tsx`.
- Vitest `[NINTRO-009|test|notice-opens-review]`, `[NINTRO-009|test|notice-goes-when-closed]` and `[NINTRO-009|test|dismissed-stays-dismissed-after-reconnecting]` in `src/desktop/devices/ui/phone-request-notices.test.tsx`; the shared subscription in `src/desktop/devices/adapters/devices-gateway.test.ts`.
- Vitest `[NINTRO-011|test|…]` in `src/desktop/devices/ui/introduced-phones.test.tsx` and `[NINTRO-012|test|…]` in `src/desktop/settings/ui/account-devices-group.test.tsx` and `src/desktop/devices/ui/devices-view.test.tsx`.
- Vitest `[NINTRO-010|test|devices-row-badge]` in `src/desktop/workspace/ui/layouts/layouts.test.tsx`.
- Browser: `verification/eval/desktop/stories/allow-last-phone.ts` and its `-webkit` twin press Allow on the last waiting phone and find the unsaved choice still said, with Close in reach (NINTRO-011).
- The notice and the dialog it opens: `devices-preview.html?notice`.
- Screenshots of the tile, the dialog (idle, allowing, expired, failed), the Review row and the Nessa Cloud line, taken in WebKit and Chromium from `devices-preview.html` and `settings-preview.html?view=accounts&directory=…`: `verification/eval/desktop/evidence/introduced-phone-approval/`.
