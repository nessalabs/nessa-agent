# Feature: A lead notices what the person writes in its project's other chats

## User intent

Saurav, 2026-12-25: "it doesn't get every single message, but it just gets
every single user's message so that it knows what the user is doing", and "it
should choose not to respond". A lead can then notice a message meant for
another chat, a change of mind, or the same work asked for twice
([issue 2952](https://github.com/nessalabs/nessa-agent/issues/2952)).

## Observations and assumptions

- A lead heard only what was written to it, and reports from work it handed
  out.
- **The primitive** is a watch: what happens in one place starts a turn in
  another. The project's lead watches the project for what the person writes.
  Nothing saves that it does: the project says which chat leads it, so turning
  the lead off ends the watch. What is saved is which messages it has not been
  told.
- A notice is told as a thread's report is: a turn from another chat, which
  links back to what the person wrote. So it is not the person's request or
  approval, the lead can't start chats in it, and it stays out of sight unless
  the lead posts ([posts](posts.md)). It can pass on what another chat needs
  ([project messages](project-messages.md)).
- The notice itself says what it is for. A lead's job is fixed when its chat is
  made, and a lead made before this can use a notice too.
- The chat the person wrote to answers as always. It never waits for the lead,
  only for its message to be saved for the lead.
- **Assumption, for Saurav:** a lead nobody ever wrote to is not started, so a
  project whose lead is not used costs nothing more.
- **Assumption, for Saurav:** a lead that shows everything it does (made before
  posts) is told nothing, since each notice would fill its chat.
- A message is saved for the lead before its chat has it. One the chat then never
  got is let go when the notice is told.
- A notice the person takes back unread counts as told.
- When Nessa can't read who sent a message, it is not told, and the log says so.
- **Left out:** a `watch` tool, with which an agent watches a chat or other
  events itself. Nothing needs it yet.
- **Left out:** words typed on a question card. They answer an agent, and are not
  a message in the chat.
- **Left out:** pictures and files. The notice says how many there were.

## Requirements

- **NOTICE-001**: What the person writes in a chat of a project is told to the chat that leads it: a few seconds later, with all else they wrote by then, and never while the lead is in a turn. Each message comes with its chat, title and turn, oldest first. One too long for its share is cut, and says so. When more wait than one notice holds (16, or its size), the newest are told, and the notice counts the older ones it left out.
  Required scenarios: lead-notices-what-the-person-writes
  Tier: pr
- **NOTICE-002**: Only what the person who owns the chats wrote themselves is told, told apart as `read_turn` does ([THREAD-003](threads.md)). What someone they share a chat with, an agent, an app, a plugin, an outside event, a workflow, an issue, an automatic answer or Nessa sent is not, nor what was written to the lead itself, in another project or in none.
- **NOTICE-003**: Who may read the project decides when a notice is told ([PVIEW-003](project-view.md)). A message of a chat that left the project or was deleted, one already taken back unread, one its chat never got, and every message once the lead is turned off are let go. So are those for a lead that has had no turn or shows everything.
- **NOTICE-004**: What a lead was not told is saved, and told after a restart. No message is told twice.
  Model rules: gateway-project-notices#ToldOnce, gateway-project-notices#NothingIsLost
- **NOTICE-005**: After the person stops a lead's work, it is told nothing until they write to it again, and a notice still waiting in its queue is withdrawn with the Stop. The same holds while it waits for a usage limit to end.
  Model rules: gateway-project-notices#ToldWhenFree
- **NOTICE-006**: A turn a notice started shows nothing in the lead's chat but what the lead posts.
  Required scenarios: lead-notices-what-the-person-writes
  Tier: pr

## Plan

- [x] `model` `docs/state/tla/services/gateway/ProjectNotices.tla`, with
  negative controls in `scripts/state-docs/probes/project-notices.mjs`.
- [x] `unit` NOTICE-001 to NOTICE-005:
  `crates/nessa-conversation/tests/conversation/project_notices.rs`, and the
  saved notices in
  `crates/nessa-conversation-stores/src/infrastructure/project_notices.rs`.
- Without a test of their own: the wait for a usage limit in NOTICE-005 (it asks
  the same question thread reports do), and the ten seconds a chat has to be
  read in.
- [x] `eval` NOTICE-001, NOTICE-006: Story
  `verification/eval/turns/stories/notice-lead-hears-what-the-person-writes.ts`
  on a local world with mock Claude and mock Codex.
