# A plugin's page uses the client Nessa's own apps use

## User intent

A plugin should be written against the Nessa client, so that changing the
server and the client is enough and plugins just work.

Sources:

- [Rights by server group, and Nessa's client in every page (#2582)](https://github.com/nessalabs/nessa-agent/issues/2582)
- Saurav, 2026-12-23: "I think plugins should use our client sdk in a way no that
  way we only can change our server and clients and plugins just work?"

## Decisions

- Nessa puts the client into the page as it opens it, as `window.nessa`
  (`NessaPage` in `@nessa/client`). A plugin that packed its own copy would keep
  the version it was built with.
- `nessa.client` is the calls by topic that every program has
  ([the groups](../client/groups.md)), less those no plugin may make. What differs is
  the connection: `PageSession` sends each request to the window as `nessa/call`, in
  place of a WebSocket. So a method opened to plugins is in every page with nothing
  written for them.
- `nessa.client.files` is no topic of methods: putting a file's bytes into a chat,
  and reading them back, is several calls and a check. It is the app's own
  `client.files` ([GROUPS](../client/groups.md)), so both name a refusal alike.
  Only the way the bytes travel is the page's.
- The window relays as before ([PLUGIN-003](plugins.md)): on the app's own
  session, with Cedar's one decision at the gateway. The page's client keeps no
  list of methods and checks no right. What `nessa.client` leaves out comes from
  the manifest, and the gateway refuses it as well. It never sees a credential.
- The rest of what a page and the window say to each other is beside the client:
  `context`, `onContext`, `onCommand`, `open`, `theme`, `onTheme`. The names on the
  wire have one owner, `pageMessages` in `@nessa/client/internal`, which the window reads.
- The page says it listens (`nessa/ready`) only once something subscribes to its
  context or commands. The window hands a picked command to the first document
  that listens, so a page that speaks the messages itself would otherwise lose
  its command to a client it does not use.
- A refusal carries the gateway's message and details beside its code, since the
  client's own errors read them. `error.message` on the wire stays the code.
- A refusal also carries `applied`, `no` or `unknown`. The window's bridge decides
  it for its own refusals, since only the bridge knows whether it had sent the
  call. A page that reads none takes `unknown`.
- A closed app session is a lost connection, not a refusal. So a read, or a change
  the gateway remembers by its request ID, is asked again by the rules of every call
  ([calls](../client/calls.md)).
- While the plugin's session reconnects, the window keeps the page's calls, within
  the same bounds as while it opens, and sends them once it is back. So a repeat
  waits in the window, and the page needs no timer. Only the window sees that
  session, so it alone knows when to send.
- After a dropped connection the session comes back with the same credential, and a
  remembered change is recognized. When the session was replaced there is a new
  credential. A plugin keeps its principal, so a comment is still recognized, but
  a sent message is remembered for one credential: its repeat is refused as a
  conflict if the first arrived. The call then says `unknown`, and nothing is done twice.
- Two windows with one plugin share one session's place, so opening it in one closes it in
  the other, and a repeat in one can end a call that is out in the other. No call is asked more than three times, so it stops.
- A request says how long it may take (`atLeastMs`), as it does over a socket.
  Otherwise the window would give up on starting a chat in its project while the
  gateway is still at it.
- Rejected: posting the client as a module the page imports. The page has no
  network and an opaque origin, so there is nowhere to import it from.
- Rejected: opening a socket from the page. It would need the credential there.

## Limits

- A page follows at most 64 things at a time, and the pages of one plugin share the 64 of
  its connection. It says how far it has taken what it was told. Past 64
  changes it has not taken, the window keeps the rest for it, up to 1,024 or 8 MiB.
  Beyond that the follow ends and the page's loop opens it again.
- The window holds 16 calls of a page at a time. A call that the page gave up on, by
  its time limit or a cancel, keeps its place once it was sent, until the gateway
  answers or the window's own limit passes, because a sent call can't be called back.
- The client adds about 600 KB of script to each page, parsed as it opens. A test holds it
  under a limit ([CALL-009](../client/calls.md)).

## Requirements

- **PAGECLIENT-001**: Every plugin page Nessa opens in its window has `window.nessa` before the page's own first script runs. It is the client this Nessa was built with, whatever the plugin was built against.
  Required scenarios: there-before-the-page, script-cannot-end-early, page-works-through-the-client
- **PAGECLIENT-002**: A call through `nessa.client` is one `nessa/call` with the method, the params as JSON would carry them, and the wait the client asks for, which the window's own request keeps. Its answer is checked against the method's declared result, as over a socket.
  Required scenarios: call-is-relayed, params-as-json, wait-reaches-the-session, page-works-through-the-client
- **PAGECLIENT-003**: A refused call rejects with the code, message and details the gateway gave. A call the window could not send or lost rejects with the window's code. `nessa.refusal` reads that code from whichever error a call rejected with. While every permission of the plugin is off, each call is refused as `not_allowed`, and the next one works once the person turned one on.
  Required scenarios: refusal-keeps-code-and-details, refusal-reaches-the-page, all-off-is-not-allowed, refused-chat-command-says-why, page-works-through-the-client
- **PAGECLIENT-004**: The page says it listens once, when something first subscribes to its context or commands, and never before. The latest context is given to each new subscriber. A command that arrives while nothing hears commands is given to the first that does, once.
  Required scenarios: silent-until-asked, context-to-late-subscriber, command-kept-for-first-hearer, page-works-through-the-client
- **PAGECLIENT-005**: A page that speaks the messages itself works as before: the client's ids are its own, so neither takes the other's answer.
  Required scenarios: ids-do-not-meet
- **PAGECLIENT-006**: Nessa's CSS tokens in the page follow its theme, and `nessa.theme` with them. `onTheme` hears a change of theme, not of tokens alone.
  Required scenarios: tokens-follow-theme
- **PAGECLIENT-007**: `nessa.client.files` works in a page. An upload goes over the plugin's session, one piece after another, and the last answer is what the chat keeps. A refusal has the code the same upload has elsewhere, and says whether anything was stored when the gateway did. A file is read back in ranges, and handed over only when it is the one named.
  Required scenarios: uploads-in-pieces, upload-refusal-named, reads-back-checked, page-works-with-artifacts
- **PAGECLIENT-008**: `nessa.client` has a plugin's calls by topic ([GROUPS-006](../client/groups.md)), and each keeps the rules of every call ([calls](../client/calls.md)) over the page's session. A refusal says whether the change may have happened: as the gateway said, `no` when the window never sent it on, and `unknown` when it was sent and the answer lost, or when the window cannot tell whether it left.
  Required scenarios: call-is-relayed, request-id-in-the-page, wait-reaches-the-window, window-waits-as-usual, refusal-says-applied, page-works-through-the-client
- **PAGECLIENT-009**: When the page gives up a call, by its time limit or a cancel, it tells the window. A call the window still held because the plugin's connection was opening or coming back is dropped and never sent. One already sent is left alone.
  Required scenarios: page-says-it-gave-up, given-up-is-not-sent
- **PAGECLIENT-010**: When the plugin's session closes before a call was answered, the page asks again for a read or a remembered change, with the same request ID and at most three times in all. Any other change fails as lost, and may have happened. A call the window never sent on fails at once as not connected. While the session reconnects, the window keeps the page's calls and sends them once it is back; if it does not come back, they were never sent.
  Required scenarios: held-while-reconnecting, lost-read-asked-again, remembered-keeps-its-id, other-change-asked-once, never-sent-fails-at-once, asks-end, closed-session-in-a-window
- **PAGECLIENT-011**: A page follows with the same loop as every client ([following](following.md)); the window only carries what it asks and what it is told, in order. Two pages of a plugin share its session and neither is told the other's. A page that is replaced or closed stops what it followed, and one whose session drops is told so once and opens again from its place.
  Required scenarios: same-follow-in-a-page, asks-again-from-its-place, relays-each-follow-event, one-session-many-pages, stops-when-it-goes, ended-when-the-session-goes, follows-in-every-order
- **PAGECLIENT-012**: When another window takes over the plugin's session, this one takes it back only when the person is in it. So two windows with one plugin do not close each other's sessions in turn.
  Required scenarios: yields-to-the-window-in-use, yields-while-it-reconnects

One follow of a page, as the window holds it:

```mermaid
stateDiagram-v2
    [*] --> Asked: the page asks
    Asked --> Told: the gateway answers
    Asked --> [*]: refused, said once
    Told --> Told: a change, handed on
    Told --> Keeping: 64 changes not yet taken
    Keeping --> Told: the page took some
    Keeping --> [*]: 1,024 or 8 MiB kept, ended with again
    Told --> [*]: ended, or the session dropped, said once
    Told --> [*]: the page stops, goes or is replaced
```

## Order

| While | Then | Result |
| --- | --- | --- |
| Nothing subscribed | the window has a command | It waits in the window; nothing is lost |
| Subscribed to context alone | a command arrives | Kept, and given to the first command subscriber |
| A command is kept | another is picked | The later one is kept, as the window keeps one |
| A call by topic is out | the app's session drops or is replaced | Asked again if it is a read or remembered; otherwise it fails as lost |
| The app's session reconnects | the page makes a call | The window keeps it and sends it once the session is back |
| The window keeps a call | the session does not come back | Answered `app_session_closed`, never sent; the next call opens a session |
| The app's session reconnects | the last page of the plugin goes | The session is closed and does not come back |
| A page follows | the session drops | Its follow ends with `again`, once; the page's loop opens it from its place |
| A page stopped a follow | the window still holds changes for it | They are dropped |
| Another window took the session | a page follows or calls here, and the person is elsewhere | It waits until the person is in this window |
| A call waits for the connection | the page gives it up | Dropped; the opening connection sends the rest |

## Verification

- PAGECLIENT-002, 003, 004, 005, 006, 007:
  `packages/nessa-client/src/entrances/page-client.test.ts`.
- PAGECLIENT-008: the same file, the bridge's exhaustive check in
  `src/desktop/installed-apps/model/frame-bridge.test.ts`,
  `src/session/adapters/client/dev-session.test.ts`, and
  `verification/eval/desktop/stories/app-page-client.ts`.
- PAGECLIENT-009: `page-client.test.ts`, the bridge's exhaustive check
  (`ACallGivenUpBeforeItWasSentIsNeverSent`) and
  `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts`.
- PAGECLIENT-010: `packages/nessa-client/src/entrances/page-client.test.ts`,
  `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts`, the exhaustive
  checks in `src/desktop/installed-apps/model/`, and
  `verification/eval/desktop/stories/app-page-session-closed.ts`.
- PAGECLIENT-011: `page-client.test.ts`, `packages/nessa-client/src/presentation/app-relay-api.test.ts`,
  `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts` and the exhaustive check in
  `src/desktop/installed-apps/model/frame-follows.test.ts`.
- PAGECLIENT-012: `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts`.
- PAGECLIENT-001: `src/desktop/widgets/app/sandbox/page-client.test.ts` (the script
  as the window ships it, run in a page) and
  `src/desktop/widgets/app/ui/sandboxed-document-frame.test.tsx`.
- PAGECLIENT-002, 003: `src/desktop/installed-apps/adapters/frame-bridge-driver.test.ts`.
- PAGECLIENT-001 to 004: `verification/eval/desktop/stories/app-page-client.ts` (a
  page with nothing of its own but `nessa` starts a chat in its project, writes a
  record, opens the chat, and is told why a refused call was refused).
