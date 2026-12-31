# Text messages: what the person says to others, read on this Mac

## User intent

Saurav, 2026-12-31: "we can have iMessage as a plugin ... when users install
iMessage, we do need full disk access to read those ... The frontier models are
really good at just querying the database. The small models might need CLI"
([#3395](https://github.com/nessalabs/nessa-agent/issues/3395)).

On a made-up copy of the database, Claude Haiku read every time one hour wrong
when it queried the database itself, and answered well with a helper that told
names and local times. So Nessa owns four calls that say what a person would
see, and the plugin, a chat and Nessa's own card use the same ones.

This document is reading. Asking for the access, the plugin itself and sending
come after it, on the same issue.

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
  refused by Cedar, `messages.their_person_only`. Their paired phone is refused
  too, until it has a screen for this. A server that signs people in through an
  organization belongs to nobody, so it answers that this is no Mac.
- **Reading is its own right, everywhere only.** A plugin has no messages of its
  own. The setup sheet says that codes sites text are among them.

Rejected: handing agents the database file, since each would work out times,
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
- **MESSAGES-002** [test]: `messages.findPeople` answers each person the words match, by name, nickname, number or address, with every number and address they have and when they last wrote or were written to, the latest first. Somebody in a talk who is not in Contacts is found by their number or address.
- **MESSAGES-003** [test]: One number is one address however it is written. A number that two people in Contacts share is told without a name.
- **MESSAGES-004** [test]: A message is told in its own words, from its plain text or else its styled copy. A copy that can't be read gives no words and stops nothing.
- **MESSAGES-005** [test]: `messages.list` takes a person's name, number, address or a talk's id. A number or an address takes the talk with that person alone, or else the groups they are in. A name takes everybody it matches and the groups they are in. When it is nobody the call is refused with `messages_nobody_found`.
- **MESSAGES-006** [test]: Days and minutes, asked for and told, are this computer's, also across a change of the clock. The last day or minute asked for is included.
- **MESSAGES-007** [test]: Words are searched in every message, whatever their case.
- **MESSAGES-008** [test]: The newest messages that fit are told, and `next` asks for the ones before them. No message comes twice and none is left out.
- **MESSAGES-009** [test]: Unread means sent by somebody else and not read on this Mac. A reaction is never unread.
- **MESSAGES-010** [test]: A reaction names the message it is about, and a file its name and, while it is on this Mac, where it is.
- **MESSAGES-011** [test]: Reading changes neither Messages nor Contacts.
- **MESSAGES-012** [test]: An answer holds names, times, talks and files as they are above, and is cut to what one answer holds, which it says.
- **MESSAGES-013** [test]: A request that makes no sense is refused before anything is read: a limit outside 1 to 200, empty words, or a day that is none. A `next` nobody gave is refused too.

- **MESSAGES-014** [test]: Only the person whose Mac it is reads them, in their window, in their terminal and through plugins they allowed. Another admin of the same server is refused with `not_allowed`. A server that signs people in through an organization answers that this is no Mac.

What a plugin may read is [APPRIGHT-022](plugin-rights.md#requirements).

## Verification

- MESSAGES-001 to MESSAGES-011: `spec_messages_*` in
  `crates/nessa-messages-apple/tests/messages.rs`,
  `crates/nessa-messages-apple/src/body.rs` and
  `crates/nessa-messages/src/address.rs`, over databases the tests make up.
- MESSAGES-001, MESSAGES-012 and MESSAGES-013: `spec_messages_*` in
  `crates/nessa-gateway-messages/tests/messages.rs`. The days themselves are in
  `crates/nessa-messages/src/time.rs`.
- MESSAGES-014: `messages.their_person_only` in Cedar's table of requests,
  `spec_messages_014_*` in `crates/nessa-server/src/composition/text_messages.rs`,
  and the story `plugin-reads-messages`, where another admin of a real server is
  refused.

## Cost

`messages.list` walks the messages the request names from the newest, O(n) in
those it looks at and at most 200,000. It orders ids first and loads words one
message at a time, and what SQLite sets aside stays in memory. The rest reads the
talks and contacts once and compares them, O(talks × contacts).

## Not here

- Full Disk Access given to Nessa's server is had by every program it starts,
  agents' shells included. It is decided with the access screen, before the
  plugin ships.
- Sending. It will need the person's press on the card.
- A contact's photo.
