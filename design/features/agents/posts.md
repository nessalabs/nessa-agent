# Feature: A chat that shows only what its agent posts

## User intent

Saurav, 2026-12-25: "we can hide the regular turns and just show the message
it chooses to post to the main chat", "that way we can have it working in the
background and the users don't see the regular turns", and "it should be
exactly like a normal chat, like no change in UI, just that the UI has that
post message tool that it renders the chat out of for coordinator chats".

An agent that runs a project works mostly without the person: reports wake it,
it checks on threads and hands out work. Its chat should hold what the person
needs to read, and nothing else.

## Observations and assumptions

- Whether a chat shows only posts is a fact of the chat, not of the role: any
  chat could be made so. Only a project's coordinator chat is, today.
- It is fixed when the chat is first opened and never after its first turn.
  The agent is told how its chat shows in its job, which is kept as the chat
  was made with ([channels](../../../docs/design/channels.md)), so the two
  never disagree. A coordinator chat made before this keeps showing
  everything.
- The gateway leaves out the rest, so the Mac app, the phone and a plugin draw
  an ordinary chat. The Mac app does one thing more: it keeps the sign that the
  agent works while a post is the last thing shown.
- **Assumption, for Saurav:** a turn the person wrote to that posts nothing
  after their message shows its last reply, so they are not left without an
  answer. The worst case is an answer said twice.
- A post the agent was already writing when the person's message went into the
  turn counts as made after it. If the agent then answers in its reply alone,
  the reply does not show
  ([the state page](../../../docs/state/services/gateway/turn-posts.md)).
- **Assumption, for Saurav:** the sign that the agent works also shows while
  it works on something the person did not ask for, since the composer offers
  Stop then.
- The agent and `sessions.getTranscript` still read the whole chat. A fork
  copies whole turns, so it holds what the first chat did not show.
- A background task still running, or a call waiting on a review, has no row in
  the chat; the review itself shows.
- Nessa does not ask the agent to show a file it named
  ([named files](../desktop/named-file-nudge.md)): the person may not have seen
  the name.
- Reviews, questions, published files, notes and the plan above the composer
  show as in any chat. The plan's card inside the chat does not.

## Requirements

- **POST-001**: A post is saved with the turn that made it and shows at once as a message of that turn. The agent is told it was posted only once it is saved. The same text posted again with no message in between shows once.
  Model rules: gateway-turn-posts#ToldIsSaved
- **POST-002** [provable]: A turn at work shows that it works. An ended turn shows its last reply when no post came after the last message of the person's in it, unless another agent's message started it and the person wrote nothing into it; otherwise nothing beside its posts. The same holds for a turn that goes on with another.
  Model rules: gateway-turn-posts#ThePersonIsAnswered, gateway-turn-posts#BackgroundIsSilent, gateway-turn-posts#EndedIsNotWorking
  Proof: `proof_post_002`
- **POST-003**: A chat that shows only posts shows none of a turn's other words, its tool calls, or a message another agent sent, in the chat, its earlier turns and its line in the list. Why a turn failed or was stopped shows, and what a turn did when it ended well with no words since the person last wrote.
  Required scenarios: lead-chat-shows-only-posts
  Tier: pr
- **POST-004**: Any turn of the owner's agent may post in its own chat, a turn a report started too. A chat that shows everything refuses it with `chat_shows_everything`. A turn makes at most 16 posts, each at most 32 KiB.
- **POST-005**: A project's coordinator chat shows only posts from its first turn when it was given the job that says so. A chat with a turn is never changed.

## Plan

- [x] `model` `docs/state/tla/services/gateway/TurnPosts.tla`, with negative
  controls in `scripts/state-docs/probes/turn-posts.mjs`.
- [x] `kani` POST-002: `proof_post_002` in
  `crates/nessa-projection-core/src/posts_proofs.rs`.
- [x] `unit` POST-001: `crates/nessa-session-records/tests/session_records/posts.rs`
  and `post_records` in
  `crates/nessa-agent-engine/tests/application/agent_execution/sessions/manager.rs`.
- [x] `unit` POST-002, POST-003: `crates/nessa-projection/tests/posts.rs`, and
  the sign of work in
  `src/desktop/workspace/adapters/gateway/gateway-views.test.ts`.
- [x] `unit` POST-004: `only_the_owners_agent_posts` in
  `crates/nessa-conversation-stores/tests/conversation/access_policy.rs`, and
  `a_post_says_something_within_its_bound` in
  `crates/nessa-agent-tools/src/post_tool.rs`.
- [x] `unit` POST-005: `crates/nessa-conversation/tests/conversation/channels/coordinator_and_style.rs`.
- [x] `eval` Story
  `verification/eval/turns/stories/post-lead-chat-shows-only-posts.ts` on a
  local world with the Chromium window, mock Claude and mock Codex.
- [ ] `ui` Read the work a chat does not show, from the chat's details.
