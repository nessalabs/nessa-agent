# Handing a chat to a person and back

## User intent

Saurav, 2026-12-27: two people, each on their own computer and subscription, pass a
chat to each other and back. It has one owner at a time. The giver agrees and the
receiver accepts. What was handed off can't be changed afterwards, and two histories
are never merged.

Issue: [#2985](https://github.com/nessalabs/nessa-agent/issues/2985).

## The pieces

| Piece | What it does alone |
|---|---|
| An invitation | One person asks another to take something. Nessa Cloud decides how it stands |
| A parcel | A sealed bundle under an invitation that only one person can open |
| Where a chat runs | The one saved record a chat has already, with two more kinds: handed off and received |
| Taking a history in | The same file as for [a chat that moves](chat-move.md), under an ID of the receiver's own |

A machine does at once what its owner's computer orders. A person answers later, or
never. So the orders between machines and the invitation between people stay apart,
and only the packing and the record are shared.

## Requirements

- **HANDOVER-001**: The giver and the receiver never both write, in any order of their steps, with late and repeated orders. The one exception is a receiver's computer that hasn't heard yet that the chat was taken back, or that is signed out for good because its account was deleted.
  Required scenarios: never-both-in-any-order
- **HANDOVER-002**: The receiver's chat opens only after they accepted, on one computer at a time.
  Required scenarios: opens-only-once-accepted
- **HANDOVER-003**: The giver can always get the chat back without the receiver doing anything, also when what came back can't be opened or never arrives whole. What the receiver's agent is doing stops as soon as its computer hears of it.
  Required scenarios: the-giver-gets-it-back-alone, also-when-what-came-back-never-opens, the-giver-takes-it-back-at-any-time, a-chat-taken-back-while-it-works-is-shut-and-then-stopped, a-chat-that-is-someone-elses-is-stopped-at-work, a-cancel-stops-what-is-being-sent
- **HANDOVER-004**: An invitation that ended never changes. A late or repeated order does nothing.
  Required scenarios: an-end-never-changes, an-invitation-that-ends-gives-the-chat-back, declining-what-is-over-says-so-and-records-nothing
- **HANDOVER-005**: What was handed back arrives, or the giver chose to go on without it, or it is lost and the app says so.
  Required scenarios: no-work-is-lost-without-a-word, work-that-cant-be-opened-is-told-and-can-be-left, a-giver-who-is-gone-leaves-the-chat-with-the-receiver, accepting-again-never-erases-what-was-made, another-account-is-told-which-one-to-sign-in-with
- **HANDOVER-006**: A step that was cut off goes on. A copy is opened or erased, never left, and what is handed back is not sent forever.
  Required scenarios: no-copy-is-left, a-lost-call-at-every-step-carries-on, work-that-expired-is-sent-again
- **HANDOVER-007** [provable]: From every saved state and every answer of the service, the giver's next step opens the chat only once it can't be the receiver's any more, and the receiver's opens it only once it is theirs.
- **HANDOVER-008**: Only the one who owns a chat hands it off, takes it back, hands it back or sees that it is handed over. Cedar decides.
  Required scenarios: only-the-owner-hands-a-chat-over
- **HANDOVER-009**: A chat at work, on another machine, received, or outside a project is not handed off, and neither is one for a username nobody has. Nothing is made then, and the person reads why. A received chat needs its agent set up here before it is accepted.
  Required scenarios: what-cant-be-handed-off-stays-and-nothing-is-made, an-agent-that-isnt-set-up-is-named-and-nothing-is-kept
- **HANDOVER-010**: The receiver gets the whole history and goes on from it, and the giver gets it back with what was added. Its agent asks before it acts on the receiver's computer, whatever the giver allowed. Nessa Cloud can read none of it.
  Required scenarios: a-chat-goes-to-someone-and-comes-back-whole, a-chat-to-a-person-and-back
- **HANDOVER-011**: Before a chat goes, the giver reads what goes and what stays.
  Required scenarios: the-dialog-says-what-goes
- **HANDOVER-012**: Every step is recorded with who and why. Deleting a chat ends its hand-off first.
  Required scenarios: every-step-is-recorded-with-who, a-deleted-chat-ends-its-hand-off-first, a-step-that-was-not-recorded-yet-is-recorded-first
- **HANDOVER-014**: A received chat has an ID of its own, and its history is the sender's: only the ID it opens with changes. Taking it in again adds nothing, and what is new in a longer one is added. A chat that holds a history of its own is refused, and so is a damaged file. Nothing is added then.
  Required scenarios: the-same-history-under-an-id-of-its-own, taking-it-in-again-adds-only-what-is-new, a-history-comes-back-under-its-first-id, a-chat-with-its-own-history-is-refused, a-damaged-file-adds-nothing, another-record-version-is-refused
- **HANDOVER-015**: A chat that is handed off does not run here, and a received one runs only once it is open. Neither moves to another machine, no order from another machine changes or deletes it, and it isn't listed as a place. A chat that was on a box before keeps its trips and its boxes, so it can move again afterwards.
  Required scenarios: only-an-open-one-runs, it-moves-to-no-machine, no-machine-orders-it, the-record-is-read-back-as-it-was, a-chat-that-was-on-a-box-moves-again-afterwards, a-step-from-before-is-still-noted
- **HANDOVER-016**: In the window, only a chat that isn't handed over, or a received one that is open, takes messages, is forked or is moved. One rule says so to every place that asks. In any other state the chat stays readable, and a bar in the composer's place says where it is, with the one step its owner can take. Taking a chat back first says that the other person's messages are left out.
  Required scenarios: only-an-open-chat-takes-messages, only-an-open-chat-is-moved, a-bar-with-its-one-step, taking-back-says-what-is-left-out, a-person-hands-a-chat-over-and-gets-it-back
- **HANDOVER-017**: Hand off is offered only for a chat of one's own, on this computer, in a project, neither moving nor handed over, while signed in to Nessa Cloud. Every other state offers the one step that can be taken in it, or none.
  Required scenarios: offered-only-where-it-can-apply, one-step-for-each-state
- **HANDOVER-018**: Handoffs belong to a project. A project's New tab offers Handoffs only while there is something in it, with a count of the invitations that wait for an answer, and it opens as a tab. It lists the invitations, what is still arriving and what was sent from that project. An open received chat is an ordinary chat and isn’t listed. An invitation, and a chat while it arrives, isn’t in a project’s list of chats yet, so every project lists it, and accepting it there puts the chat into that project. The sidebar has no place for it, except in the layouts that have no New tab. Invitations are asked for once a minute while the window is seen and when the tab opens. No chat list waits for them, and nobody is asked while signed out. Another account drops the invitations of the one before. An accepted chat opens by itself once it is here, while the tab is still shown.
  Required scenarios: quiet-until-something-is-there, each-project-lists-its-own, asked-for-once-a-minute-while-seen, signed-out-asks-for-nothing, another-account-shows-its-own, received-and-sent-in-one-place, opens-by-itself-once-here
- **HANDOVER-019**: When a step did nothing, the person reads why where they asked for it: in the dialog, on the bar or on the invitation. A step without an answer is looked up, or an acceptance asked for again: what was done counts as done, and otherwise nothing is claimed.
  Required scenarios: no-answer-is-looked-up, a-refusal-is-handed-to-who-asked, a-refused-step-says-why-on-the-bar
- **HANDOVER-020**: Handing off and accepting need the person's account key on this computer. When it isn't here, the window makes or opens it first, in place, and then goes on with what was asked. When the person puts that off, nothing is sent and what they typed stays. While it waits the person can still leave, and then nothing is sent.
  Required scenarios: handing-off-opens-the-key, a-key-put-off-sends-nothing, leaving-while-the-key-is-read, accepting-opens-the-key
- **HANDOVER-021**: What one person does shows at the other at once. Nessa Cloud tells both computers to look when an invitation changes, the gateway looks and tells its windows, and a window reads again. Being told says only to look. A change that comes while the gateway is looking is looked at again. The gateway and the window also look by themselves about once a minute, for what they weren't told.
  Required scenarios: a-change-shows-as-soon-as-the-service-says-look, a-change-during-a-look-is-not-missed, is-read-again-as-soon-as-the-gateway-says-that-it-changed; with two windows a-person-hands-a-chat-over-and-gets-it-back (HANDOVER-016), which waits at most 15 seconds for each change; between two computers `pnpm local:check-handover` in nessa-pages (LOCAL-042)

## Rules of the later steps

They move into the list above with the step that builds them.

| Rule | Promise | Check |
|---|---|---|
| 010 | The receiver also sees who wrote what, and what did not travel | test |
| 012 | Every box a deleted chat was on before forgets it too | test |
| 013 | A received chat moves to another computer of its owner, never runs on both, and goes on from the newest copy | model |

## Plan

- [x] `prepare` A history is taken in under a new ID, and the record of where a chat runs has the kinds handed off and received.
- [x] `cloud` Invitations and their parcels in Nessa Cloud.
- [x] `domain` The next step of the giver and of the receiver, tried in every order, and sealing a parcel for the other person.
- [x] `calls` The use cases, the adapters and the calls, tried with two computers and a stand-in cloud.
- [x] `window` Hand off, the list of invitations, the bar in place of the composer, Hand Back and Take Back. The chat alone travels.
- [ ] `files` Files, pictures and artifacts go along and come back.
- [ ] `own` A received chat moves to another computer of its owner.
- [ ] `reading` The giver reads the receiver's chat live.

```mermaid
stateDiagram-v2
  state "The giver's chat" as g {
    [*] --> handed: hand off
    handed --> open: declined, cancelled, expired or gone
    handed --> takingIn: handed back
    takingIn --> open: saved here
    handed --> open: taken back
  }
  state "The receiver's copy" as r {
    [*] --> held: accept
    held --> openThere: the service says it is theirs
    held --> erased: anything else
    openThere --> returning: hand back
    openThere --> shut: taken back
    returning --> shut: arrived
    returning --> openThere: the giver is gone
  }
```

```mermaid
sequenceDiagram
  participant B as Bob's window
  participant BG as Bob's gateway
  participant S as Nessa Cloud
  participant AG as Alice's gateway
  participant A as Alice's window
  B->>BG: accept
  BG->>S: accept
  S--)AG: over the inbox's socket: look at invitations
  AG->>S: how does it stand?
  S-->>AG: accepted
  AG->>AG: save it
  AG--)A: handovers.listChanged
  A->>AG: handovers.list
```

The next steps are `Giver::next` and `Seat::next` in `nessa-handover-core`.

Taking a history in is O(n) in its length, and a step on the record is O(1).

## Left out

- The two computers keep chats in the same saved format. A history from a Nessa with
  another format is refused.
- A chat that was forked names the chat it came from by an ID that the receiver
  doesn't have.
- A giver who deletes their account while the chat is with someone else leaves it with
  that person. Their own copy stays readable and closed, since only the account that
  gave the chat can ask for it.
- Why a hand-off ended, such as "alex declined", stands in the chat's details beside where
  it runs. The chat itself only takes messages again.
- A saved record that can't be read leaves its chat out of what the window hears, and the
  list says it isn't whole. The window then offers a composer, and the server refuses what
  is sent. Naming such chats, so the window keeps them closed, comes later.
- The window hears of at most 500 chats that are handed over, those that are over last.
  Past that, the same holds as for a record that can't be read.
- Take Back and the project of an acceptance belong to whoever asked first. Two windows of
  one person that answer the same step at the same moment aren't told apart: a late Take
  Back also counts for a newer hand-off of that chat, and a late acceptance opens the chat
  in the project that was chosen first.
