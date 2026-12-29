# Documents and apps shared with people outside

## User intent

A person can invite anyone with a Nessa account to a document. They type in it
together, live, from the web or from their own Nessa, and what they type lands
in the owner's document. The owner can change who can open the document, and
take somebody off it, who then loses the page at once.

Sources:

- Saurav, 2026-12-22 05:27Z and 07:29Z: apps, documents and the Library share
  one infrastructure. A document is public (anyone reads) or private (only
  picked, signed-in people). Removing someone is enforced by the server.
- Saurav, 2026-12-29 09:09Z: what is kept in Nessa Cloud is encrypted at rest and
  opened with Nessa's keys. There is no end-to-end encryption for it.
- [The plan](https://claude.ai/artifact/H6ju9RK5aBNpp3TDsjgxhR), "Docs with
  anyone". He approved starting the build at 08:04Z.
- Nessa Cloud's side: `contract/live/live.md` and
  `contract/releases/releases.md` in `nessalabs/nessa-pages`.
- The charts and models:
  [carrying edits](../../../docs/state/services/gateway/shared-doc.md) and
  [switching](../../../docs/state/services/gateway/shared-doc-switch.md).

## Observations and assumptions

- **The gateway's document is the truth** ([Live documents](live-docs.md)). The
  page's room in Nessa Cloud is a mirror that people outside type into. Access
  for people on this gateway, versions, comments and the agent's edits stay
  with the gateway.
- **The room doesn't read a change**, so it takes ones the document can't: a
  broken one, or one under somebody else's writer number. The gateway checks
  every change as if it came from a stranger.
- **People outside pick their own writer number**, 2^31 or above, at random.
  The gateway hands out the ones below. The first change under a number ties it
  to the person who made it.
- **The page's record is written before a switch is settled**, so any record read
  after a switch began already has it. The record is the one say on what is
  carried: a page without one is left.
- **One gateway carries a page**, the one that published it.
- **Nessa Cloud keeps the previous room for seven days.** An owner
  who is away longer after switching elsewhere loses what was typed in it since
  the gateway last read it.
- **A saved copy names no authors.** The room lets one person inside, the host,
  write the copy that stands for all changes so far. When that is somebody
  outside, their word is all the gateway has: new text in it is credited to the
  page, not to a person, and it could carry text under somebody else's number,
  also one from here that no open window has. If that person is offline with
  typing they have not sent, that typing is ignored later. It takes a copy made
  by hand by someone who may edit.
  A copy that puts other text under a number the document already has is
  replaced.
- **An app's own code never runs in the gateway.** Moving an app's content runs
  only Nessa's script, in a small JavaScript engine (QuickJS) that has no files,
  network or clock. People in the room write what it reads, so they could make
  it slow, greedy or crash on purpose. So the engine runs in a program of its
  own: the gateway's own file, started with one word. It ends itself the moment
  what it was given and what the script holds pass 1 GB, the gateway stops it after 120 seconds, and it
  ends when the gateway is gone. An answer larger than the largest saved copy
  the gateway can read, 64 MB, is refused. The gateway itself reads at most
  128 MB of an app's history before it gives up. One app is moved at a time. Whatever goes wrong
  in it, the gateway keeps running and the page keeps waiting for its content.
- The gateway takes the service's word for who changed what, and that no change
  is left out.
- **The document's log and its saved versions are in two databases.** They can
  go back to different moments. Text of a newer version is typed in again under
  a new number of the gateway's own, which the room lacks. That is how the
  gateway sees that its lost text is here twice. An agent's edit made before the
  room was read again looks the same, and then what people outside typed on the
  lost text is dropped with it.
- **A change from the owner's account may hold somebody else's text**, because
  the gateway sends again what a room lost. It is credited to the owner. If the
  gateway's log had lost that person too, their number becomes the owner's, and
  they type on once they open the page again.
- People who may only comment can read here. A document's room carries no
  comments or actions in version one: no window sends them, and one that did
  would lose them with the next saved copy.

## Requirements

- **SHAREDDOC-001** [model]: Whatever is lost or stops, the document has every change from outside that it can take, the room gets every change made here, nobody gets their own change back, and a saved copy is exactly the changes it stands for.
  Model rules: gateway-shared-doc#BothSidesTheSame, gateway-shared-doc#NothingForgotten, gateway-shared-doc#OutsideIsKept, gateway-shared-doc#CopyIsExact, gateway-shared-doc#NoEcho, gateway-shared-doc#ReplacedKeepsAll
- **SHAREDDOC-002** [model]: Changing who can open a page loses nothing, opens the page only once its content is there, and always ends.
  Model rules: gateway-shared-doc-switch#NothingLeftBehind, gateway-shared-doc-switch#FilledBeforeOpen, gateway-shared-doc-switch#NeverStuck, gateway-shared-doc-switch#SwitchFinishes
- **SHAREDDOC-004**: How far the room was read, what may be sent and what a saved copy holds are the sync engine's to say ([Carry a log to a remote room](https://github.com/nessalabs/sync-engine/blob/main/docs/state/shared-log-carry.md)): changes one number at a time, at most one of ours waiting for an answer, a copy made only from what the room has. The gateway gives a change to the document before it tells the carrier, compares the two while nobody can type in between, and begins with a new carrier when something doesn't add up.
  Required scenarios: a-change-stays-small-after-many-corrections, a-welcome-that-does-not-add-up
- **SHAREDDOC-005**: People typing here and outside at once, with lost connections, repeated messages and stopped gateways, end with the same text on both sides.
  Required scenarios: both-sides-type, connection-lost-before-the-answer, gateway-stops, random-edits, content-replaced-elsewhere, unsaved-content-comes-back, cursors-leave-with-the-connection, cursors-go-both-ways, who-is-shown-from-outside
- **SHAREDDOC-006**: A change from outside is saved under the person Nessa Cloud names, after the owner's right to edit was asked again. A change under somebody else's writer number is not taken, and a change that is refused ties its number to nobody.
  Required scenarios: outside-person-is-the-author, another-persons-number, a-refused-change-ties-no-number-to-anyone, owner-may-no-longer-edit
- **SHAREDDOC-007**: What the document can't take is skipped, the rest is kept, and the room's content is replaced with the document. Each such replacement within an hour waits longer than the one before: none, 30 seconds, 5 minutes, then 30 minutes. A change made here that is too large to send as one also replaces the content, at once and uncounted, since only people with the right to edit here can cause it.
  Required scenarios: broken-changes, replaced-while-someone-types, waits-longer-each-time, saved-copy-with-other-text, a-failed-replacement-is-not-counted
- **SHAREDDOC-008**: The carrier does what the contract asks for each way a connection ends or a message is refused: it joins again, waits longer each time, reads the page again, or stops. Whether it may write in a room is only ever the service's answer to a change; the gateway works nothing out from its role.
  Required scenarios: every-end, every-join-refusal, every-change-refusal, waits-as-long-as-it-was-told, waits-grow, limit-reached, sign-in-ended, owner-may-only-look, owner-may-write-again, refused-again-and-again, a-long-outage-is-asked-less-often, asked-to-look-while-it-joins
- **SHAREDDOC-009**: Moving a document's content after a switch loses nothing and can be repeated after a stop at any step.
  Required scenarios: both-ways, stopped-at-every-step, switched-twice, asked-twice-at-once, old-room-is-gone, service-says-public-when-the-owner-did-not
- **SHAREDDOC-014**: An app's content moves the same way: from the old room's saved copy and the changes after it, in order, with who made each. It loses nothing, can be repeated after a stop at any step, and leaves comments out when a private app goes public. When it can't be moved, the new room stays empty and closed to everyone but the owner, and nothing is thrown away.
  Required scenarios: both-ways, random-switches, stopped-at-every-step, switched-twice, a-move-that-fails-changes-nothing, a-saved-copy-nobody-can-read, more-history-than-the-gateway-holds, an-app-nobody-saved-was-put-back, the-service-leaves-out-a-change, the-service-swaps-the-saved-copy, only-its-owner-moves-an-app, service-says-public-when-the-owner-did-not, follows-the-record, changes-that-cannot-be-read-are-left-out
- **SHAREDDOC-015**: The gateway runs the app script's own code to move an app's content and gets the same bytes as the script does, within a limit of time and memory. Giving up stops the work.
  Required scenarios: same-bytes-as-the-app-script, too-much-time-or-memory, memory-runs-out-at-any-moment, given-up-halfway, one-long-step-is-stopped-too, one-long-step-keeps-to-the-memory, deep-content-is-only-a-change-it-cannot-read, a-program-that-is-not-there, ends-when-nobody-waits, one-app-at-a-time, nothing-runs-on-after-giving-up, an-answer-nobody-could-read-back, the-gateway-program-moves-an-app
- **SHAREDDOC-010**: The page's record says what is carried. A record read before a switch never undoes it, and a page without a record is left.
  Required scenarios: carrying-follows-the-record, an-old-record-never-undoes-a-switch, a-page-with-no-record-is-left
- **SHAREDDOC-017**: The gateway follows the pages it has recorded for the signed-in account, and settles the one that was switched before publishing goes on. Pages, owners or an account it can't read are not known, never none. Once the person signed out of Nessa Cloud nothing is carried any more, while a vault that is locked again changes nothing. It starts as soon as a sign-in or an opened vault can be read. A switch that could not be finished is refused before the page moves. A page whose document is gone here is not carried.
  Required scenarios: the-kept-pages-say-what-is-carried, not-known-is-never-nothing, signing-out-ends-the-sharing, a-switch-moves-the-document-of-the-kept-page, a-page-whose-document-is-gone, shared-content-hears-of-a-move, a-sign-in-is-told-once-it-can-be-read, content-that-cannot-be-settled-refuses-before-the-page-moves, lost-live-settings-are-still-heard-of, readers-are-asked-while-somebody-keeps-them, a-document-turned-on-is-carried-to-its-room, a-switch-takes-the-words-along, disconnecting-leaves-the-room
- **SHAREDDOC-011**: The stand-in for Nessa Cloud's live service and the real adapter give the same answers to the same calls, and a slow, absent, refusing or malformed service changes nothing in the document.
  Required scenarios: port-contract-page, port-contract-content, port-contract-connection, port-contract-refused-join, port-contract-failures, service-slow, service-absent-refusing-or-malformed, nobody-is-there
- **SHAREDDOC-012**: Removing someone closes their page before the owner is answered, on the local cloud.
  Required scenarios: removed-while-typing
- **SHAREDDOC-018**: On a slow line sharing is slow, never stuck. Everything sent or read may take a minute and as long as its size needs at 32 KiB a second. Typing goes both ways while a saved copy is on its way, and the connection keeps saying it is there while changes that came in wait to be read.
  Required scenarios: typing-goes-on-during-a-slow-copy, a-large-change-leaves-on-a-slow-line, keeps-pinging-while-nobody-listens, larger-gets-longer
- **SHAREDDOC-019**: When the gateway's document goes back to an earlier moment, after a power cut or from a backup, the room still has what it lost. It comes back with all that was typed on top. A change from the owner's own account may bring text under numbers from here, and nobody else's may. What the owner types on the web stays under their own number. When the document already got its text again from a newer saved version, taking it from the room too would show it twice, so the room's content is replaced with the document instead.
  Required scenarios: the-log-went-back, the-log-went-back-and-its-versions-did-not, an-agent-edits-while-a-copy-is-saved-outside, a-packed-copy-brings-back-what-was-lost-here, the-owner-types-on-the-web-too
- **SHAREDDOC-020**: Every call about shared documents holds the pass of the sign-in it is made for ([CSIGN-002](cloud-sign-in.md)). When somebody signs out, the connection to each room closes at once and nothing more is asked for them.
  Required scenarios: signing-out-closes-the-line-and-asks-nothing-more

## Cost

n is the document's size, c the size of one change, p the people on a page, d
the shared pages of a gateway.

- A change either way: O(c) to send, and O(n) to work out what the
  room lacks. It carries only what the room lacks, and not what was deleted
  before, so its size doesn't grow with the document's age. Changes made while one is on its way go together, so typing costs
  O(n) for each round trip, not for each letter.
- Memory: O(n) twice for a page that is open, the document and the mirror.
- One connection for each shared page. An idle one costs the service nothing.
- People: O(p) for each read of the list, every few seconds only while an
  invite is open. After that once when the page changes.
- A switch: O(n + changes since the last saved copy). For an app, each change can
  also cost O(pieces x content) at worst, as in the app script. Twenty thousand
  honest changes took four seconds.
- Starting a gateway, or signing in again: O(d) connections.

## Plan

- [x] `model` SharedDocCarry and SharedDocSwitch, with their
  controls in `scripts/state-docs/probes/shared-doc.mjs`.
- [x] `core` `nessa-shared-docs-core`: the switch's next
  step, and the answers to every end and refusal, with Kani proofs.
- [x] `shell` `nessa-shared-docs`: the ports and a stand-in for each, the
  carrier and the switch.
- [x] `docs` Carrying a change under another person in `nessa-docs`.
- [x] `adapters` The live service over HTTPS and WebSocket.
- [x] `apps` Moving an app's content on a switch, with the app script's own code.
- [x] `wiring` Starting it in the gateway, over the kept pages.
- [x] `engine` The carrying itself moved to the sync engine's `Carry`.
- [x] `run` The local cloud from both sides. Start `pnpm local --fresh` in
  `nessa-pages`, then `cargo test -p nessa-shared-docs --test shared -- --ignored`.

## Adversarial review

- Equal numbers don't mean equal text. A host outside could save a copy with
  other letters under numbers the document has, and the carrier then sent empty
  changes without end. It now sends only what changes the room's text, and
  replaces the room's content when nothing would.
- An old copy of the record could start the mode from before a switch. A record
  read before the switch no longer counts for that page.

- The first carry model counted a change as dealt with and saved it later. A
  stop in between lost it, because the room was told the number was held. Now
  the document saves first.
- "Make the room equal to the document" and "never overwrite what someone just
  typed" clash when a change can't be taken. The carrier now takes everything
  that fits before it replaces, and the service refuses a replacement that
  hasn't seen the last change.
- The first switch model named the room it came from as the content's place. Two
  switches in a row pointed at an empty room.
