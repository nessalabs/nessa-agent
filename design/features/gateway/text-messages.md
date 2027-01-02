# Text messages: what the person says to others, read on this Mac

## User intent

Saurav, 2026-12-31: "we can have iMessage as a plugin ... when users install
iMessage, we do need full disk access to read those ... The frontier models are
really good at just querying the database. The small models might need CLI"
([#3395](https://github.com/nessalabs/nessa-agent/issues/3395)).

On a made-up copy of the database, Claude Haiku read every time one hour wrong
when it queried the database itself, and answered well with a helper that told
names and local times. So Nessa owns five calls that say what a person would
see, and the plugin, a chat and Nessa's own card use the same ones.

This document is reading, who macOS lets read, and sending from a message card.

## The pieces

| Piece | What it is |
| --- | --- |
| Library | The person's messages on this computer, behind one port: who they know, their talks, what was said |
| Person | A name in Contacts with every number and address it has |
| Talk | One conversation in Messages, with one person or a group |
| Moment | A time as milliseconds, and in words on this computer's clock |

`messages` in the calls are these. What a person and an agent say in Nessa is a
session's, and a chat is Nessa's own word for one, so these are talks.

## Decisions

- **Apple's files keep the record.** Each call reads the databases of Messages
  and Contacts as they are now, read-only. Nessa keeps no copy.
- **Names and local times are told, never left to work out.** Every message
  carries who wrote it and when on this computer's clock, beside the number and
  the milliseconds.
- **A number is the same however it is written.** `+1 604 555 0142` and
  `(604) 555-0142` find the same person. Two contacts with one number give
  no name, since either could be the wrong one.
- **Words come from the copy Messages draws.** Newer messages have no plain
  text, only a styled copy, so both are read.
- **What is missing is an answer.** `messages.getAccess` says the first thing
  missing, and for Full Disk Access the program to let in, so a screen can help.
- **Only the person whose Mac it is.** Their window, their terminal and the
  plugins they allowed read their messages. Another admin of the same server is
  refused by Cedar, `messages.their_person_only`. A paired phone is refused
  too, theirs included, by `messages.no_paired_device`, until it has a screen for
  this. A server that signs people in through an
  organization belongs to nobody, so it answers that this is no Mac.
- **Nessa itself has the access, and its server asks it.** macOS lists an app
  once, so the person lets in Nessa and nothing else. Saurav, 2027-01-01: "why
  are we asking for nessa message this permissons we should ask for the whole
  app only". macOS starts Nessa's server by itself, outside the app, so the
  server, the agents and the terminals it starts don't get what Nessa has. For
  one question the server starts the app's own program without a window. That
  program asks macOS in Nessa's name, answers, and ends.
- **Nessa answers only its own server.** That keeps an agent's shell from asking
  it by the way. It is no wall: any program of the person's can ask Nessa for
  their messages, as their terminal does, and one that puts itself in the
  server's place is answered too. It is asked for messages only, never a file.
- **A text is sent from a card, not to a number.** The window names the card a
  person pressed, and the server reads the number from it. One record for each
  thing an agent wrote on a card says whether its text is going, out, not out or
  unknown. The press, every other button and the agent's own changes ask it.
- **Reading is its own right, everywhere only.** A plugin has no messages of its
  own. The setup sheet says that codes sites text are among them.

Rejected: an app of its own for the reading, "Nessa Messages" (2026-12-31 to
2027-01-01), since people then let in a name they don't know. Access for the
server, since everything it starts would have it. Asking the open window, since
messages are read while it is closed too. Handing agents the database file, since each would work out times,
names and styled text again, and small models get it wrong. Keeping an index of
the messages in Nessa, since it would be a second copy of the most private
thing on the Mac.

## How a call goes

```mermaid
sequenceDiagram
    participant C as Plugin, agent or window
    participant G as Gateway
    participant M as Messages and Contacts on this Mac
    C->>G: messages.list with Mia
    G->>M: may I read you?
    alt macOS says no
        G-->>C: not ready, Full Disk Access is missing
    else
        G->>M: who is Mia, what was said
        G-->>C: messages with names and local times
    end
```

## Requirements

- **MESSAGES-001** [test]: `messages.getAccess` names the first thing that stands in the way: this is no Mac, Full Disk Access, or Messages was never used. For Full Disk Access it says which program to let in. Every other call is then refused with `messages_not_ready` and says the same.
- **MESSAGES-002** [test]: `messages.findPeople` answers each person the words match, by name, nickname, number or address, with every number and address they have and when they last wrote or were written to, the latest first. Somebody in a talk who is not in Contacts is found by their number or address. `messages.listTalks` with words answers only the talks they match, by the talk's own name or by somebody in it, however old the talk is.
- **MESSAGES-003** [test]: One number is one address however it is written. A number that two people in Contacts share is told without a name.
- **MESSAGES-004** [test]: A message is told in its own words, from its plain text or else its styled copy. A copy that can't be read gives no words and stops nothing.
- **MESSAGES-005** [test]: `messages.list` takes a person's name, number, address or a talk's id. A number or an address takes the talk with that person alone, or else the groups they are in. A name takes everybody it matches and the groups they are in. When it is nobody the call is refused with `messages_nobody_found`.
- **MESSAGES-006** [test]: Days and minutes, asked for and told, are this computer's, also across a change of the clock. The last day or minute asked for is included.
- **MESSAGES-007** [test]: Words are searched in every message, whatever their case.
- **MESSAGES-008** [test]: The newest messages that fit are told, and `next` asks for the ones before them. No message comes twice and none is left out.
- **MESSAGES-009** [test]: Unread means sent by somebody else and not read on this Mac. A reaction is never unread.
- **MESSAGES-010** [test]: A reaction names the message it is about and is left out once it was taken back, and a file its name and, while it is on this Mac, where it is.
- **MESSAGES-011** [test]: Reading changes neither Messages nor Contacts.
- **MESSAGES-012** [test]: An answer holds names, times, talks and files as they are above, and is cut to what one answer holds, which it says. A talk comes with its last message or reaction: the first 200 letters of its words, and its first file. An entry says too when its words end early, or how many more numbers, people or files it has than are here.
- **MESSAGES-013** [test]: A request that makes no sense is refused before anything is read: a limit outside 1 to 200, empty words, or a day that is none. A `next` nobody gave is refused too.

- **MESSAGES-014** [test]: Of those who ask Nessa, only the person whose Mac it is reads them, in their window, in their terminal and through plugins they allowed. Another admin of the same server and a paired phone are refused with `not_allowed`. A server that signs people in through an organization answers that this is no Mac.

- **MESSAGES-015** [test]: In the Mac app only Nessa.app reads. Its server starts the app's own program for one question, also when the server runs from its copied folder. That program asks macOS in Nessa's name, answers exactly what reading in the server would, and ends, and no window opens. When it can't be started, breaks or takes longer than 20 seconds, which is less than the call itself may take, the call failed and says why; it is never told as access that is missing, and the server never reads instead. `messages.getAccess` names Nessa.app as the program to let in. A server the app did not start, as in development, reads by itself.

- **MESSAGES-016** [test]: The iMessage plugin ships with Nessa. Its page is laid out like Apple's Messages: the talks beside the open one, each with the photo, the last message and a mark when something is unread, and a search by name or number. The search shows what it finds among the listed talks at once, and then every talk on the Mac that fits, however old. When that can't be asked, it says so. A wide page opens the newest talk by itself. A reaction is drawn on its message, or as its own line when that message is not loaded, and the time stands where more than an hour passed. When there are more talks than one answer holds, the end of the list says how to find the others. It never sends. While something is missing it says what, and which program to let in, and looks again every few seconds while it is on the screen, and when the person comes back to it. When it may not read any more, what it had read is gone from the page.
  Required scenarios: talks, a-talk-is-read, asks-for-what-is-missing, refused-or-failed, earlier-messages, the-last-one-pressed, laid-out-like-messages, photos-a-few-at-a-time, found-by-name-or-number, found-however-old

- **MESSAGES-018** [test]: `messages.getPerson` says who Contacts has behind a number or address, and gives the person's small picture when it is one person who has one. It says when nobody has it and when several people share it. Somebody saved without a name is told by the number or address itself. When Contacts can't be read it fails, and never says that nobody has it. A picture that can't be read, is no picture or is too large for one answer beside the names is left out, and the names are still told.
- **MESSAGES-019** [test]: `messages.send` sends the words given to the number or address on an open message card, whose agent asked for a button that sends. It names the card, never a number. The text goes into the talk that is with exactly that number, or else as a new one, and never to a number that only ends the same. It is refused to plugins, paired devices and lent keys, and the command line and the agents' tools don't have it. Every send is written down before it starts, with the number and the words, and is forgotten with its chat. What an agent last wrote on a card goes out at most once, whoever pressed, and a later press is answered with the words that went out. A new text that the agent writes on the card is another text, also when nobody knows whether the one before went out. If Messages doesn't say whether it went out, or that couldn't be written down, the answer is "unknown", and it is never tried again. A text that surely did not go out may be tried again, and the refusal says what stood in the way: not this computer, macOS waits for the person's yes, the person said no, or Messages failed.
  Required scenarios: at-most-once, end-not-written-down, forgotten-with-its-chat, only-from-a-card, exactly-that-number, words-as-given, not-allowed, waits-for-a-yes, unknown
- **MESSAGES-020**: In a real window, a wide iMessage page shows the talks beside the newest one, with bubbles on their sides from the top and a reaction on the corner of its message. A narrow one shows either the talks or the open one, and Back returns. A reaction taken back is gone when the person comes back to the page. A click on the search box shows at once that it takes the typing, and a talk too old for the list is found there.
  Required scenarios: laid-out-like-messages, laid-out-like-messages-webkit
  Tier: merge
- **MESSAGES-017** [test]: The page asks for Full Disk Access with one press, for Nessa, and shows the talks once macOS allows it. It says that the access covers all files, that Nessa uses it only for messages, and that other programs on the Mac can ask Nessa for them. Where Nessa can't ask, the page says how to do it by hand.
  Required scenarios: asked-with-one-press, by-hand

Its tools reach every chat by [LENT-013](../agents/lent-tools.md#requirements).
What a plugin may read is [APPRIGHT-022](plugin-rights.md#requirements).

## Verification

- MESSAGES-001 to MESSAGES-011: `spec_messages_*` in
  `crates/nessa-messages-apple/tests/messages.rs`,
  `crates/nessa-messages-apple/src/body.rs` and
  `crates/nessa-messages/src/address.rs`, over databases the tests make up.
- MESSAGES-001, MESSAGES-012 and MESSAGES-013: `spec_messages_*` in
  `crates/nessa-gateway-messages/tests/messages.rs`. The days themselves are in
  `crates/nessa-messages/src/time.rs`.
- MESSAGES-014: `messages.their_person_only` and `messages.no_paired_device` in
  Cedar's table of requests, `spec_messages_014_*` in
  `crates/nessa-server/src/composition/text_messages.rs`, and the story
  `plugin-reads-messages`, where another admin of a real server is
  refused.

- MESSAGES-015: `spec_messages_015_*` in `crates/nessa-messages-helper`, and
  `scripts/desktop/messages-in-nessa.test.mjs` for the app the server asks. Who
  may ask it is `spec_messages_019_only_nessas_own_server_may_ask_it` there.
  What macOS then allows is tried by hand on a Mac.

- MESSAGES-016: `imessage.test.ts` and `page.test.ts` in
  `packages/nessa-client/examples/imessage`, and the
  story `imessage-in-every-chat`, which adds the plugin in a real window.

- MESSAGES-020: the stories `imessage-page` and `imessage-page-webkit`.
- MESSAGES-017: `page.test.ts` beside it, and `spec_messages_017_*` in
  `crates/nessa-messages-helper`. The drag itself is tried by hand on a Mac.

- MESSAGES-019: `spec_messages_019_*` in `crates/nessa-messages-apple` against a
  stand-in for `osascript`, in `crates/nessa-messages-store` and in
  `crates/nessa-gateway-messages`. Sending through the real Messages app is tried by
  hand on a Mac: no check may write to anyone.

- MESSAGES-018: `spec_messages_018_*` in `crates/nessa-messages-apple` and in
  `crates/nessa-gateway-messages`, and the story `person-on-a-message-card`, where
  a card in a real window shows the picture.

## Cost

`messages.list` walks the messages the request names from the newest, O(n) in
those it looks at and at most 200,000. It orders ids first and loads words one
message at a time, and what SQLite sets aside stays in memory. The rest reads the
talks and contacts once and compares them, O(talks × contacts).

## Not here

- An agent that signs in with the person's own Nessa credentials, as their
  terminal does, can ask what their terminal may ask. The helper keeps agents from the files, not from the messages.
- Keeping a program that already runs as the person from texting. One with the
  person's own credentials, or a full shell, can ask Messages itself, where macOS
  asks the person once.
