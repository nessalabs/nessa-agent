# Full chat access for a plugin

## User intent

A plugin can work with every chat a person has, so it can shape Nessa to what
they want: a side chat, a search over old work, a daily summary (Saurav,
2026-12-21: "there needs to be a full permission for all chats"). The person
turns this on for one plugin, sees what it means, and can turn it off.

Sources:

- [Plugin views, chat access and chat actions (#2454)](https://github.com/nessalabs/nessa-agent/issues/2454)
- [Plugins](plugins.md), PLUGIN-004, PLUGIN-009 and PLUGIN-016

## Decisions

- One new permission, `allChats`, named as `allIssues` is. It covers listing,
  reading, following, starting, messaging, stopping and forking. Rejected: one
  permission a verb, which asks a person seven questions about one choice.
- `readOthers` stays the narrower ask, and this work makes it real: list, read
  and follow, never change. A plugin that only summarizes asks for less.
- "Every chat" is every chat of the person who set the plugin up, on this
  gateway. It is never a group's chat, or one another person shared.
- The plugin acts as itself, for that person. A message it sends names the
  plugin, and never reads as the person's own.
- A plugin never answers a review or a question, changes a chat's access,
  deletes a chat, or moves one. Those stay the person's.
- A plugin is trusted as an app installed on the person's computer is (Saurav,
  2026-12-22): what they allow it, it gets whole. The permission is the gate,
  and its card says what it gives.
- A message to a chat runs with that chat's access, full access included
  (Saurav, 2026-12-22, chosen over reading those chats without sending). The
  `allChats` card says so before the person turns it on. By the same rule a
  fork keeps its source's access, and a plugin with `allChats` may start a
  chat at any access. One that names none still starts at `auto`.
- Cedar decides both halves: whether the plugin may make the call
  (`appCredential.call`), and whether it may do so on that chat.

## Requirements

- **APPCHATS-001**: `allChats` and `readOthers` are critical permissions: each
  is its own card on the setup sheet, never folded, off until the person turns
  it on. The `allChats` card says that the plugin can send messages to agents
  in any chat, including those with full access to the computer.
  Required scenarios: critical-cards, off-until-allowed
- **APPCHATS-002**: With `readOthers` or `allChats` on, a plugin lists, reads
  and follows every live chat its person owns. Without them it reaches only
  those made for it (PLUGIN-016), and a chat it may not reach answers as one
  that does not exist.
  Required scenarios: read-others-reads, neither-is-own-only, other-owner-refused, deleted-chat-refused
- **APPCHATS-003**: With `allChats` on, a plugin starts a chat in any of the
  person's projects, and sends, steers, stops and forks in any chat they own,
  whatever access its agent has. A fork keeps its source's access, and a new
  chat may ask for full access, which without `allChats` is refused.
  `readOthers` alone allows none of these.
  Required scenarios: all-chats-sends, all-chats-starts-in-project, all-chats-forks, full-access-chat-sent-to, all-chats-starts-at-full-access, read-others-changes-nothing
- **APPCHATS-004**: Turning either permission off, or uninstalling, ends the
  access at once: a call already on an open session is refused, and a followed
  chat stops arriving.
  Required scenarios: turned-off-mid-session, followed-chat-stops
- **APPCHATS-005**: Each start, message, stop and fork records the plugin, the
  person it acts for, the chat, and the outcome, refusals included. The chat
  shows the plugin as the sender.
  Required scenarios: change-is-audited, refusal-is-audited, sender-is-the-plugin

## Verification

Not built yet. Each scenario names its check when it is.
