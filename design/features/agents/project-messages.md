# Feature: A woken lead messages its project's other chats

## User intent

Saurav, 2026-12-25, chose that a lead woken by a report may message chats its
project already has, "within the project", with a limit, and that it may not
start new ones. When one chat finds something another needs, the lead can pass it
on without waiting for the person
([issue 2961](https://github.com/nessalabs/nessa-agent/issues/2961)).

## Observations and assumptions

- A turn an agent's message started could use none of the thread tools
  ([threads](threads.md)). A lead that heard from one chat what another needed
  could only post it and wait.
- **The primitive** is who may message a chat. Cedar decides it for one chat at a
  time, from one fact: which chat leads the project that chat is in
  (`conversation.message_project`). It is the fact that decides who may read it
  ([PVIEW-003](project-view.md)).
- A turn a report started and one a notice started
  ([project notices](project-notices.md)) are the same kind of turn: another
  chat's message started both.
- The message is the lead's own. The person did not write it or agree to it, and
  the chat that gets it can see that: its turn is one an agent's message started,
  so it can't start or message chats itself.
- Two chats could keep a lead busy for hours with nobody looking. So the lead
  must hear from the person now and then. The count is read from the lead's own
  history, and nothing new is saved for it.
- **Assumption, for Saurav:** ten turns in a row. What the person writes in
  another chat of the project counts as hearing from them once the lead is told.
- A lead's job is fixed when its chat is made. A lead made before this still has
  the older text, which says that it can't; the tool's own text says that it can.
- **Left out:** answering a question another chat asked the person. Only the
  person answers those.
- **Left out:** a limit on messages in one turn. Each one starts at most one turn,
  and that turn can't message anyone.

## Requirements

- **STEER-001**: In a turn another chat's message started, a report or a notice, the chat that leads a project can `send_message` to the project's other chats, as a turn or as a passive note. The message is the lead's own, and its reply comes back as a report.
  Required scenarios: woken-lead-messages-its-project
  Tier: pr
- **STEER-002**: Nothing else opens in such a turn. A chat of another project or of none, the lead's own chat, a sender that does not lead the project, and a project whose lead is off are refused, also when that changed since the call was allowed and before the message is sent, and so are `create_thread`, `subscribe`, `stop_thread` and `close_thread`. In a turn the person started, nothing changes.
- **STEER-003**: In such a turn the lead can't pass on the person's words with `attach`: for a chat it may message, that is refused with `own_words_only`, nothing is sent, and the refusal is in the audit record. Its message never joins a turn that someone else started; it waits for its own.
- **STEER-004**: A lead that has run more than ten turns in a row without the person is refused with `waits_for_person`, and told to post or ask and then end its turn. A turn the person wrote, or a notice of what they wrote in another chat, starts the count again. The refusal is in the audit record.

## Plan

- [x] `unit` STEER-001 to STEER-004:
  `crates/nessa-conversation/tests/conversation/project_messages.rs`, and who may
  in `crates/nessa-conversation-stores/tests/conversation/access_policy.rs`.
- [x] `eval` STEER-001: Story
  `verification/eval/turns/stories/steer-woken-lead-messages-its-project.ts` on a
  local world with mock Claude and mock Codex.
- No model: each call is decided once, from facts read in that call.
