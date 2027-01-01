# Feature: Reminders on chats, kept by the gateway

## User intent

Saurav, 2026-12-30: "do we have ability for indidivual threads to remind
sometimes i dont want to look into those", with a section of the Chats page for
the chats set aside, and after a prototype: "lets impmeent that reminder thing".

Issue `#3378`. The window's side is [Reminders in the window](../desktop/chat-reminders.md).

## Observations and assumptions

- One person can have several windows on a gateway, and a phone. A reminder set
  in one is wanted in all.
- An answer can be lost, and the request is then sent again.
- A chat can be read by several people. One setting it aside changes nothing for
  the others.
- A message can be on its way while its writer sets the chat aside.

## Decisions

- **One fact for a chat and a person: set aside, until a time or with none.**
  Whether it is due is worked out from that and the clock, by whoever shows it.
  The gateway needs no timer, and a computer that slept is right at once.
- **Four calls.** List, follow, set and delete. Setting again replaces.
- **A message from the person clears it.** It is the gateway that does this, so
  it holds for a message from any window or phone.
- **A deleted chat has no reminder.** They are cleared where a deletion is
  recorded, which every way of deleting a chat passes, not by the call that asked.
  When that fails, or reminders were off, the next start clears the reminders of
  every chat that has a deletion record.
- **Only the reminder that was there when the message came is cleared.** Each
  carries the revision it was set at, and that is what is compared.
- **Reminders are a person's own.** No agent, plugin, guest or visitor reaches them.

## Who owns what

| Fact | Owner |
|---|---|
| What an ask does to a chat's reminder, and how many are kept | `nessa-reminders-core` |
| Repeated requests, and the record's words | `nessa-reminders` |
| Each person's reminders, their revision, and the record of changes | `nessa-reminders-store` |
| Who may use them | Cedar, in `nessa-reminders-store/src/cedar` |
| Whether a chat may be seen by the one who asks | `SeesChats`, as for opening a chat by reference |
| Whether a reminder is due | the window's `model/reminders.ts` |

## What happens to a chat's reminder

| While | This happens | Then |
|---|---|---|
| none is kept | set | kept, at the next revision |
| one is kept | set, with the same time or another | replaced, at the next revision |
| one is kept | clear | gone |
| none is kept | clear | nothing changes, and the answer is a yes |
| one is kept | the person's message to the chat is accepted | gone |
| a message is being sent | set | the new one stays when the message is accepted |
| one is kept | a message is refused | it stays |
| one is kept | the chat is deleted, by anyone and in any way | gone |
| a chat is being deleted | set | refused `reminder_session_not_found`, none is kept |
| 500 are kept | set for another chat | refused `reminders_full`, nothing is dropped |
| a set was made and its answer lost | the same request again | the same answer, not made again |
| a set was made, then cleared | the same set request again | the first answer, and it stays cleared |

## Rules

- **REMINDERS-001**: Each person has their own reminders, one for a chat, and they outlive a restart.
  Required scenarios: each-person-has-their-own-and-they-outlive-a-restart, reminders-are-what-was-asked
- **REMINDERS-002** [provable]: A set keeps the time asked for at a later revision than any before it. A clear leaves none. At most 500 are kept, and one more is refused without dropping any.
  Required scenarios: every-ask-does-what-it-says, one-more-than-the-most-is-refused
- **REMINDERS-003** [provable]: An accepted message clears the reminder that was there when it came, and never one set after. A deleted chat has none.
  Required scenarios: a-message-clears-only-what-was-there, an-accepted-message-is-heard-of-and-a-refused-one-is-not, only-the-persons-own-message-clears, a-deleted-chat-has-no-reminder, every-chat-of-one-deletion-loses-its-reminder, every-deletion-clears-the-reminders-of-its-chat, a-start-clears-what-a-deletion-could-not, one-set-after-the-clearing-goes-when-it-is-cleared-again, a-chat-deleted-while-it-is-set-aside-keeps-none
- **REMINDERS-004**: The same request again is answered as before and not made again. The same request id for something else is refused.
  Required scenarios: a-repeat-is-answered-and-not-made-again
- **REMINDERS-005**: Every change leaves a record of who made it, for whom, for which chat, why, and what was there before. The record is written with the change or neither is.
  Required scenarios: the-record-says-who-why-and-what-was-there
- **REMINDERS-006**: Who follows reminders is given all of them first and again after each change.
  Required scenarios: followers-are-told-of-a-change, only-its-own-follow-is-opened, followed-from-the-client
- **REMINDERS-007**: Only the person themselves lists, follows, sets and clears their reminders, and only for a chat they may read. The reminders' Cedar policy decides the first. A refusal by it is logged, and with no answer from it nothing is shown.
  Required scenarios: the-policy-admits-only-the-person-themselves, only-the-person-themselves-is-answered, a-chat-that-may-not-be-read-is-not-found

## Known limits

- A chat moved to a cloud box keeps its reminder on the gateway it was set on.
  A message sent to it there does not clear that one. The window's Clear does.
- A message that was taken, but whose answer could not be read back, does not
  clear the reminder. The next one does, and so does the window's Clear.
- A message sent again, whose first sending found nothing to clear, can clear a
  reminder that was set in between.

## Not here

A phone alert or a macOS notice when a reminder is due, reminders set by an
agent, and reminders of a team.
