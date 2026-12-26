# Feature: A lead sees its project's other chats

## User intent

Saurav, 2026-12-25, asked for a better lead: when a message came to the lead,
it woke another chat to ask how things stood, though nothing needed asking. A
lead should look before it answers. Saurav also decided that a lead follows
every chat of its project, the ones a person started too, and that its tools
are general ones made of primitives, not lead features
([issue 2923](https://github.com/nessalabs/nessa-agent/issues/2923)).

## Observations and assumptions

- The window shows which chats wait on the person, work or are idle. It works
  that out itself, from what a list row carries. No agent could read it.
- The lead's job told it to message the chat that has the work whenever its
  own chat did not hold the answer, so it did. The job now says to look first.
- `read_turn` follows a message to where it came from. It cannot say which
  chats there are.
- A chat's agent keeps its name for the caller: the server knows which chat
  calls, so no tool asks for a project or for the calling chat.
- One fact decides who may read: which chat leads the project the other chat
  is in. A project with its coordinator turned off has no lead.
- A turn another person started through a share is asked about as that person,
  who does not own the project's other chats, so it reads none of them.
- **Left out:** a chat whose last turn failed reads as idle. The list has that
  only for chats whose agent runs, and a state that changes when an agent is
  put away would mislead. The chat's words say it.
- **Left out:** the state on the list rows the apps read. The apps keep
  working it out until they can take it from here.

## Requirements

- **PVIEW-001**: `list_threads` answers the lead with each chat of its project that anything was said in: its thread ID, title, state, last line, time, plan counts and open question, and which one is asking. Archived chats are left out unless asked for. Those waiting on the person come first, then those at work, then the rest, newest first in each; past its limit it says how many it left out.
  Required scenarios: lead-reads-its-project
  Tier: pr
- **PVIEW-002** [provable]: A chat waits on the person while a question or a review of its agent is open to them, whatever else it does; a question the decision helper still screens is not open yet. Otherwise it is working while a turn runs, archived when archived, and idle.
  Proof: `proof_pview_002`
- **PVIEW-003**: Only the chat that leads a project reads the project's other chats, in any turn of the owner's, a turn a report started too. A chat of another project, of no project, of another owner, a deleted one and a decision helper's private chat read as not found, and so does every chat once the coordinator is turned off, also when that happens while a read is under way.
- **PVIEW-004**: `read_transcript` and `search_transcript` with a `threadId` read that chat as they read the caller's own. Without one they read the caller's own chat, for every agent.
  Required scenarios: lead-reads-its-project
  Tier: pr
- **PVIEW-005**: `whoami` also names the chat's project, the chat that leads it, whether that is this one, and whether the owner started this turn. It names the project only to someone who may read the project, so not to a person the chat alone is shared with.
- **PVIEW-006**: Reading a project opens no agent and starts no turn. Each call is recorded with the chat that asked and, for a read or a search, the chat it named, a refused one too.

## Plan

- [x] `kani` PVIEW-002: `proof_pview_002` in
  `crates/nessa-projection-core/src/chat_state_proofs.rs`.
- [x] `unit` PVIEW-001, PVIEW-003 to PVIEW-006:
  `crates/nessa-conversation/tests/conversation/project_view.rs`.
- [x] `unit` PVIEW-003: `only_the_lead_reads_its_projects_chats` in
  `crates/nessa-conversation-stores/tests/conversation/access_policy.rs`.
- [x] `eval` Story `verification/eval/turns/stories/pview-lead-reads-its-project.ts`
  on a local world with mock Claude and mock Codex.
- No model: every call is one read, decided and answered at once, with no
  order between two of them to go wrong.
