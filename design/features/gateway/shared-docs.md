# Documents shared with people outside

## User intent

A person can invite anyone with a Nessa account to a document. They type in it
together, live, from the web or from their own Nessa, and what they type lands
in the owner's document. The owner can switch the document between public and
private, and take somebody off it, who then loses the page at once.

Sources:

- Saurav, 2026-12-22 05:27Z and 07:29Z: apps, documents and the Library share
  one infrastructure. A document is public (anyone reads) or private (only
  picked, signed-in people, encrypted end to end). Removing someone is enforced
  by the server.
- [The plan](https://claude.ai/artifact/H6ju9RK5aBNpp3TDsjgxhR), "Docs with
  anyone". He approved starting the build at 08:04Z.
- Nessa Cloud's side: `contract/live/live.md`, `contract/keys/keys.md` and
  `contract/releases/releases.md` in `nessalabs/nessa-pages`.
- The charts and models:
  [carrying edits](../../../docs/state/services/gateway/shared-doc.md),
  [switching](../../../docs/state/services/gateway/shared-doc-switch.md) and
  [handing out the key](../../../docs/state/services/gateway/shared-doc-keys.md).

## Observations and assumptions

- **The gateway's document is the truth** ([Live documents](live-docs.md)). The
  page's room in Nessa Cloud is a mirror that people outside type into. Access
  for people on this gateway, versions, comments and the agent's edits stay
  with the gateway.
- **The room can't read a change**, so it takes ones the document can't: a
  broken one, or one under somebody else's writer number. The gateway checks
  every change as if it came from a stranger.
- **People outside pick their own writer number**, 2^31 or above, at random.
  The gateway hands out the ones below. The first change under a number ties it
  to the person who made it.
- **One gateway carries a page**, the one that published it.
- **Nessa Cloud keeps the room of the previous mode for seven days.** An owner
  who is away longer after switching elsewhere loses what was typed in it since
  the gateway last read it.
- The service sees who changes what and when, never the text of a private
  document. It could leave a change out or name the wrong person.
- People who may only comment can read here. Comments are not carried yet.

## Requirements

- **SHAREDOC-001** [model]: Whatever is lost or stops, the document has every change from outside that it can take, the room gets every change made here, nobody gets their own change back, and a saved copy is exactly the changes it stands for.
  Model rules: gateway-shared-doc#BothSidesTheSame, gateway-shared-doc#NothingForgotten, gateway-shared-doc#OutsideIsKept, gateway-shared-doc#CopyIsExact, gateway-shared-doc#NoEcho, gateway-shared-doc#ReplacedKeepsAll
- **SHAREDOC-002** [model]: Switching between public and private loses nothing, never puts open text in a private room, opens the page only once its content is there, and always ends. A page that goes private again gets a new key.
  Model rules: gateway-shared-doc-switch#NothingLeftBehind, gateway-shared-doc-switch#PrivateStaysLocked, gateway-shared-doc-switch#EachRoomItsOwnKey, gateway-shared-doc-switch#OneKeyForRoom, gateway-shared-doc-switch#FilledBeforeOpen, gateway-shared-doc-switch#NeverStuck, gateway-shared-doc-switch#SwitchFinishes
- **SHAREDOC-003** [model]: The people who have a private page's key become the people on its list, and a removal that was answered is never undone by an earlier step.
  Model rules: gateway-shared-doc-keys#NeverGivenBack, gateway-shared-doc-keys#NeverStuck, gateway-shared-doc-keys#KeysFollowPeople
- **SHAREDOC-004** [provable]: From every valid state, each event keeps the carrier's state valid: it takes changes one number at a time, has at most one change waiting for an answer, sends only when caught up, never saves a copy past what it holds or while the room has something the document can't take, and a new generation starts it over.
- **SHAREDOC-005**: People typing here and outside at once, with lost connections, repeated messages and stopped gateways, end with the same text on both sides.
  Required scenarios: both-sides-type, connection-lost-before-the-answer, gateway-stops, random-edits, content-replaced-elsewhere
- **SHAREDOC-006**: A change from outside is saved under the person Nessa Cloud names, after the owner's right to edit was asked again. A change under somebody else's writer number is not taken.
  Required scenarios: outside-person-is-the-author, another-persons-number, owner-may-no-longer-edit
- **SHAREDOC-007**: What the document can't take is skipped, the rest is kept, and the room's content is replaced with the document. After three replacements in a row that didn't help the carrier stops and says so.
  Required scenarios: broken-change, broken-change-between-good-ones, replaced-while-someone-types, gives-up-after-three
- **SHAREDOC-008**: The carrier does what the contract asks for each way a connection ends or a message is refused: it joins again, waits longer each time, gets a new key, reads the page again, or stops.
  Required scenarios: every-end, every-refusal, waits-grow, sign-in-ended, number-missing
- **SHAREDOC-009**: Moving a page's content after a switch works for documents and apps, can be repeated after a stop at any step, and leaves nothing in the clear in a private room.
  Required scenarios: public-to-private, private-to-public, stopped-at-every-step, switched-twice, an-app-moves-unread
- **SHAREDOC-010**: Someone who accepts an invite gets the key, someone removed loses it, and when the people list can't be read nothing changes.
  Required scenarios: joined-gets-the-key, removed-loses-it, list-unknown, step-fails, public-page-needs-no-key
- **SHAREDOC-011**: The stand-in for Nessa Cloud's live service and the real adapter give the same answers to the same calls, and a slow, absent, refusing or malformed service changes nothing in the document.
  Required scenarios: port-contract, service-slow, service-absent, service-refuses, service-malformed
- **SHAREDOC-012**: Removing someone closes their page before the owner is answered, on the local cloud.
  Required scenarios: removed-while-typing

## Cost

n is the document's size, c the size of one change, p the people on a page, d
the shared pages of a gateway.

- A change either way: O(c) to lock and send, and O(n) to work out what the
  room lacks. Changes made while one is on its way go together, so typing costs
  O(n) for each round trip, not for each letter.
- Memory: O(n) twice for a page that is open, the document and the mirror.
- One connection for each shared page. An idle one costs the service nothing.
- People: O(p) for each read of the list, every few seconds only while an
  invite is open. After that once when the page changes.
- A switch: O(n + changes since the last saved copy).
- Starting a gateway: O(d) connections, a few at a time.

## Plan

- [x] `model` SharedDocCarry, SharedDocSwitch and SharedDocKeys, with sixteen
  controls in `scripts/state-docs/probes/shared-doc.mjs`.
- [ ] `core` `nessa-shared-docs-core`: the carrier's state, the switch's next
  step, the difference of two lists, the answers to every end and refusal, and
  the key's name, with Kani proofs.
- [ ] `shell` `nessa-shared-docs`: the ports and a stand-in for each, the
  carrier, the switch and the key hand-over.
- [ ] `docs` Carrying a change under another person in `nessa-docs`.
- [ ] `adapters` The live service over HTTPS and WebSocket, and the gateway's
  wiring.
- [ ] `run` The local cloud from both sides.

## Adversarial review

- The first carry model counted a change as dealt with and saved it later. A
  stop in between lost it, because the room was told the number was held. Now
  the document saves first.
- "Make the room equal to the document" and "never overwrite what someone just
  typed" clash when a change can't be taken. The carrier now takes everything
  that fits before it replaces, and the service refuses a replacement that
  hasn't seen the last change.
- The first switch model named the room it came from as the content's place. Two
  switches in a row pointed at an empty room.
