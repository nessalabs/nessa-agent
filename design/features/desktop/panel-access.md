# Mac access, shown in the panel

## User intent

Saurav, 2026-12-31: "we can check like the access we need, all the access we
need, and then show it [...] in the panel when that is not met. Even before
starting a chat [...] don't make it too verbose, just have a nice view that
shows what access we have already and what access we don't, and then clicking on
allow access would open that view, which would allow like us to drag and assign
to the access".

Tracking issue: `#3386`.

## Observations and assumptions

- The panel asks for Nessa, never for itself: macOS keeps one entry for both
  ([PERMGRANT-013](../host/permission-grant.md)). Saurav, 2026-12-31: "i dont
  want to have nessa panel ask for that access and again nessa client again if
  possible just nessa having access".
- The panel can chat without any of it: a question then carries no picture, and
  Nessa cannot type or click elsewhere. So the list can be put off with Not now.
- After an install under another signature macOS can refuse an app whose switch
  still looks on. The list goes by what macOS answers, never by the switch, and
  Allow clears the unused entry first
  ([PERMGRANT-008](../host/permission-grant.md)).
- The list belongs to the panel, not to every feature that will need access.
  `PANEL_ACCESS` names what the panel itself needs; another feature gives
  `usePanelAccess` its own list, and a new kind of access is one entry in
  [the catalog](../host/permission-grant.md).
- Not now lasts until the panel starts again, or until macOS refuses something
  that was not on the list when it was pressed.

## Requirements

- **PANELACCESS-001**: While macOS refuses anything the panel needs, a chat tab shows one list in place of the chat and its message box: what is allowed, what is not, and Allow beside each missing one. It reads macOS again whenever the panel comes to the front, and every second while the list is up, so the list leaves by itself. Off macOS, or while macOS has not answered, there is no list. The keyboard stays in the list when a row is allowed, and goes to the message box when the list leaves. A list that comes up over the message box takes the keyboard from it.
  Required scenarios: allowed-and-missing, nothing-missing, goes-when-allowed, the-mac-did-not-answer, unread-is-not-missing, keyboard-stays-in-the-list
- **PANELACCESS-002**: Not now gives the chat back. The + menu then has Allow Mac access for as long as something is missing and the chat is not busy, and access lost later brings the list back.
  Required scenarios: not-now-and-back, lost-later, always-a-way-back
- **PANELACCESS-003**: Access that counts only after reopening offers Reopen once it was added to the list. The panel then shows itself again after it restarts, once.
  Required scenarios: reopen-to-finish, comes-back-after-reopening
- **PANELACCESS-004**: In the real panel against a gateway, a person puts the list off, comes back to it from the + menu, allows what is missing, reopens and chats.
  Required scenarios: panel-allows-access-before-chatting, panel-allows-access-before-chatting-webkit
- **PANELACCESS-005**: The list never covers a chat that is working or waiting for the person, nor a notice that Nessa could not start or sign in. It does not jump in when that is over either; it shows the next time the panel comes to the front. An answer from macOS that was asked for while the chat was busy counts as busy too.
  Required scenarios: a-busy-chat-is-not-covered, a-late-answer-does-not-jump-in

## Verification

- Look: the `panel-access-*` coherence screens.
- Tests answer for macOS through `PanelAccessPort` or the stand-in host. None
  reads or changes a real permission.
