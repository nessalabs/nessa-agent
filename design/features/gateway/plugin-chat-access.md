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

- One permission, `sessions.change.everywhere` (first named `allChats`; see
  [rights by group](plugin-rights.md)). It covers listing,
  reading, following, starting, messaging, stopping and forking. Rejected: one
  permission a verb, which asks a person seven questions about one choice.
- `sessions.read.everywhere` (first named `readOthers`) stays the narrower ask, and this work makes it real: list, read
  and follow, never change. A plugin that only summarizes asks for less.
- "Every chat" is every chat of the person the plugin acts for, on this
  gateway (PLUGIN-021): the desktop window's, whichever of the owner's
  sign-ins opened the plugin. That is the person its issues already name. It is never a group's chat, or one another person
  shared.
- The plugin acts as itself, for that person. A message it sends names the
  plugin, and never reads as the person's own.
- A plugin never answers a review or a question, changes a chat's access,
  deletes a chat, or moves one. Those stay the person's.
- A plugin is trusted as an app installed on the person's computer is (Saurav,
  2026-12-22): what they allow it, it gets whole. The permission is the gate,
  and its card says what it gives.
- Full access needs `sessions.change.everywhere` for as long as it is used. With it off, a
  plugin does not act on a full-access chat, one in its own project included.
- A question an agent asks while it works on a plugin's message is the
  person's to answer. That agent does not get Nessa's own tools (publish a
  file, start a thread, change a setting) for that turn: they act as the
  person, and the plugin is not them. In a chat of the plugin's own, its agent
  keeps them. A chat in the plugin's project is the person's, so there its agent
  keeps what leading other threads takes (start one, tell it, close it, read its
  turns, keep a plan) and acts as the plugin, never as the person. Each of these
  needs the permission the plugin itself would need for it, read when the agent
  asks: what a person turned off for a plugin is off for its agent. With
  `artifacts.change` it publishes and edits documents there too, as the plugin
  may, and what it makes belongs to the plugin's place. It does not ask for more
  access, or ask through `ask_owner`, whose answer would be the plugin's to
  give. A turn of the person's that a plugin
  steers keeps the tools any turn has, and loses those only a turn the person
  alone asked for has: starting a thread, changing a setting, asking for more
  access. That stays so when the turn is cut off and resumed, or continued
  after a usage limit. A steer that never reached the turn takes nothing from
  it.
- The chat Nessa's decision helper works in is never a plugin's to reach,
  known by its id or not.
- What a plugin sent before its permission was turned off is not taken back:
  a turn it started in the person's chat runs on, and the person can stop it.
- A message to a chat runs with that chat's access, full access included
  (Saurav, 2026-12-22, chosen over reading those chats without sending). The
  `sessions.change.everywhere` card says so before the person turns it on. By the same rule a
  fork keeps its source's access, and a plugin with `sessions.change.everywhere` may start a
  chat at any access. One that names none still starts at `auto`.
- Cedar decides both halves: whether the plugin may make the call
  (`appCredential.call`), and whether it may do so on that chat.

## Requirements

- **APPCHATS-001**: `sessions.change.everywhere` and `sessions.read.everywhere` are critical permissions: each is its own card on the setup sheet, never folded, off until the person turns it on. The `sessions.change.everywhere` card says that the plugin can send messages to agents in any chat, including those with full access to the computer.
  Required scenarios: critical-cards, off-until-allowed
- **APPCHATS-002**: With `sessions.read.everywhere` or `sessions.change.everywhere` on, a plugin lists, reads and follows every live chat its person owns. Without them it reaches only those made for it (PLUGIN-016), and a chat it may not reach answers as one that does not exist.
  Required scenarios: read-others-reads, neither-is-own-only, other-owner-refused, deleted-chat-refused
- **APPCHATS-003**: With `sessions.change.everywhere` on, a plugin starts a chat in any of the person's projects, and sends, steers, stops and forks in any chat they own, whatever access its agent has. A fork keeps its source's access, and a new chat may ask for full access, which without `sessions.change.everywhere` is refused. `sessions.read.everywhere` alone allows none of these.
  Required scenarios: all-chats-sends, all-chats-starts-in-project, all-chats-forks, full-access-chat-sent-to, all-chats-starts-at-full-access, read-others-changes-nothing
- **APPCHATS-004**: Turning either permission off, or uninstalling, ends the access at once: a call already on an open session is refused, and a followed chat stops arriving.
  Required scenarios: turned-off-mid-session, followed-chat-stops
- **APPCHATS-005**: Each start, message, stop and fork records the plugin, the person it acts for (a chat's owner, when it was reached), the chat, and the outcome, refusals included. The chat shows the plugin as the sender.
  Required scenarios: change-is-audited, refusal-is-audited, sender-is-the-plugin
- **APPCHATS-006**: The agent of a chat in a plugin's project publishes a file, edits a document and answers a comment in a turn of the plugin's only while the plugin holds `artifacts.change` or `artifacts.change.everywhere`. It is refused in any other chat of the person's, in one that was deleted and in one of another organization. A turn the person started there publishes whatever the plugin may do. In a chat the plugin itself owns, outside any project, its agent keeps the tool as every owner's does.
  Required scenarios: with-the-right, without-the-right, another-chat, the-persons-own-turn

## Verification

- APPCHATS-001: `setup-sheet.test.ts` (`critical-cards`: one unfolded card,
  with the full-access sentence; `off-until-allowed`: off when the sheet opens
  and when an update asks for it the first time).
- APPCHATS-006: `spec_appchats_006_*` in
  `crates/nessa-conversation-stores/tests/conversation/access_policy.rs` (the
  rule) and `app_chats.rs` (the three tools, over the real policy), and
  `verification/eval/desktop/stories/experiments-flow.ts`, where the lead's plan
  is a document it publishes.
- APPCHATS-002, 003, 004: `spec_appchats_*` in
  `crates/nessa-conversation/tests/conversation/app_chats.rs`, over the real
  Cedar policy and a credential the test turns off:
  - 002: `an_app_that_reads_others_lists_and_reads_its_persons_chats`
    (read-others-reads), `an_app_without_either_permission_reaches_only_its_own`
    (neither-is-own-only), `another_persons_chat_is_not_there_for_an_app`
    (other-owner-refused), `a_deleted_chat_is_refused_to_an_app`
    (deleted-chat-refused).
  - 003: `an_app_with_all_chats_sends_to_and_stops_a_persons_chat`
    (all-chats-sends, full-access-chat-sent-to),
    `an_app_with_all_chats_starts_the_persons_own_chats`
    (all-chats-starts-in-project, all-chats-starts-at-full-access),
    `a_fork_an_app_makes_keeps_the_sources_access_and_owner`
    (all-chats-forks), `an_app_that_only_reads_others_changes_no_chat`
    (read-others-changes-nothing).
  - Limits of the permission: `an_app_with_all_chats_cannot_delete_a_persons_chat`,
    `an_apps_message_never_settles_a_question_asked_of_the_person`,
    `a_question_asked_in_an_apps_turn_is_the_persons_to_answer`,
    `a_turn_an_app_steers_no_longer_acts_as_its_owner_alone`,
    `an_agent_in_an_apps_own_chat_keeps_its_tools`,
    `an_agent_in_a_chat_made_for_an_app_leads_threads_there` (`access_policy.rs`),
    `a_steer_that_never_reached_the_turn_takes_nothing_from_it`,
    `a_steered_turn_resumed_after_a_restart_stays_steered`,
    `a_steered_turn_continued_after_a_usage_limit_stays_steered`,
    `the_decision_helpers_chat_is_not_there_for_an_app` (002),
    `chats_an_app_starts_for_its_person_count_toward_its_limit`,
    `work_in_a_persons_own_chat_is_not_counted_as_the_apps`.
  - 002: `a_chat_kept_for_a_peer_is_not_there_for_an_app`: a plugin's session
    has a namespace of its own, so a copy of another person's shared chat is
    not there for it.
  - 004: `a_full_access_chat_is_not_driven_once_all_chats_is_off` and
    `a_stop_ends_what_an_app_started_after_all_chats_is_off`.
- APPCHATS-002: `the_owners_desktop_window_issues_and_no_other_surface_does`
  in `crates/nessa-auth-adapters/src/local/registry/app_credentials.rs`: a
  plugin reaches the desktop window's chats, whichever of the owner's sign-ins
  issued its credential (PLUGIN-021).
- APPCHATS-003: the `app-calls-its-right` and `app-full-access` rows in nessa-auth's `policy_table_tests.rs`
  holds each call a plugin may make against each permission.
- APPCHATS-003, 004, 005: eval story
  `verification/eval/desktop/stories/plugin-chat-access.ts`, a plugin page in
  a pane: it finds the person's chat, sends to it, the chat names it, and
  turned off it sends nothing more (turned-off-mid-session).
- APPCHATS-004: `spec_appchats_004_an_app_reaches_only_while_its_credential_is_live`
  (nessa-auth) and `spec_appchats_004_a_permission_turned_off_ends_a_session_at_its_next_call`
  (nessa-gateway), which also covers followed-chat-stops: a plugin follows a
  chat only over its own session, which asks for its credential again at every
  call and on the gateway's recheck timer, and closes when it is gone.
- APPCHATS-005: `spec_appchats_005_an_apps_message_is_kept_as_the_apps_and_never_the_persons`
  and `spec_appchats_005_a_stop_an_app_asks_for_names_the_app`
  (change-is-audited; the starts and the fork above check the recorded
  creator), `spec_appchats_005_a_change_refused_to_an_app_is_journaled_and_a_read_is_not`
  (refusal-is-audited), and `gateway-views.test.ts` and `transcript.test.tsx`
  (sender-is-the-plugin).
