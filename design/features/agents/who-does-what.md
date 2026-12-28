# Feature: A project says who does what

## User intent

Saurav, 2026-12-25: "users what agents they should use for Planning, Planning
Review, Coding and Code Review and any for Doc writing", then "I don't think
this is just generic to coding. For any task". On the defaults: "whatever the
coding model is, the reviewer model can be opposite", Opus 5.5 at medium does
the work, GPT-6.1 Sol at medium reviews, Gemini 4 Neon at high plans, and
"this is depending on what users have". On 2026-12-28 Saurav moved both to the
newest: Opus 5.6 does the work and GPT-6.2 Sol reviews. On the project's main agent: "It gets
first in its system prompt, and then whenever this gets changed, you can just
inject that message into the next turn of the coordinator agent saying, hey,
this changed, and use this from now on."

A project's work has five steps: Planning, Plan review, Work, Work review and
Docs. Each has an agent, a model and a thinking level. What nobody picked is
suggested from the agents that can start here. The project's main agent is told
all five and uses them when it starts a thread.

## Observations and assumptions

- One place answers who does a step: the server. The window shows its answer
  and the main agent is told from the same answer, so they can't differ.
- What is kept is only what a person picked. A suggestion is worked out each
  time, so installing another agent changes it without anyone saving anything.
- A main agent's first instructions are fixed when it is made, because
  changing them would start its session over. Later changes go with a message.
- The main agent still decides which steps a task needs. It is not made to
  follow them.
- A thinking level was only shown in the composer until now. A thread started
  by an agent is the first thing that runs at one.
- Two people of a group that owns a project share its picks.

## Requirements

- **WHODOES-001** [provable]: The project's own agent is first, then every other agent with a usual model, in the order Nessa lists them. With nothing picked, planning goes to the first available agent that is a planner, else the first available. Work and docs go to the first available. A review goes to an available agent other than the one it checks whenever there is one, and among those to one that isn't doing the work when there is one. No step is empty while an agent is available.
- **WHODOES-002**: A suggestion names the agent's usual model, or another of its models that can start at the project's access level, at the level meant for the step when that model lists it. A project that runs on a model somebody chose, or on an agent with no usual model, keeps that model for the steps its agent does. Only an agent that is installed, signed in and starts at the project's access level is suggested.
  A model its agent no longer lists (CATALOG-038) is suggested only when the project chose it or nothing listed can start; a pick of one stays valid. A model Nessa itself used to start projects on counts as one nobody chose.
  Required scenarios: everything-is-here, only-one-company, the-usual-model-cannot-start, an-unlisted-model-is-not-suggested, the-projects-own-model, none-of-the-usual-agents, only-agents-that-are-ready-can-start
- **WHODOES-003**: A pick is kept for its step and project until it is taken back, and a reviewer's suggestion follows the pick it checks. Taking picks back returns the suggestions. A pick names an agent offered here, a model it has and a level that model lists, or no level; anything else is refused and changes nothing. A pick whose agent stops being offered stays kept, and the suggestion does the step until it is back.
  Required scenarios: kept-and-taken-back, a-review-follows-the-pick, refused-picks
- **WHODOES-004**: Only someone who may change the project's settings reads or changes its picks, and each change is recorded before it is made and again with how it ended.
  Required scenarios: not-theirs, recorded, a-failed-write-is-recorded
- **WHODOES-005**: A project's main agent is told who does what in its first instructions, after its job, with the exact agent, model and level to pass to create_thread, and access "ask" where a picked model can't start at the project's access level. No other chat is told, nor is the main agent of a team's project, whose chats follow profiles (MACC-008): a note still waiting when a project moves to a team is taken back, and what an agent was told first stays as it was.
  Required scenarios: the-main-agent-starts-with-it, the-text-names-what-create-thread-takes, told-after-the-job, a-team-projects-main-agent-is-not-told
- **WHODOES-006** [provable]: Told and current are compared when a person's message starts a turn: the same leaves nothing to say and takes back a waiting note, a difference leaves exactly one waiting note with the current text, and a waiting note that says something else is taken back.
- **WHODOES-007**: The main agent's next turn after a change carries the new list once, and the message is sent even when the list can't be read or the note can't be kept. So does its first turn when its agent takes no instructions, or when its agent was switched or opened a new session, which is given the first instructions again and none of the notes. A main agent made before this existed is told on its next turn. The window doesn't list these notes as messages.
  Required scenarios: told-once-after-a-change, changed-back-says-nothing, a-list-that-cannot-be-read, an-older-main-agent, an-agent-that-takes-no-instructions, a-session-opened-anew, not-shown, picked-in-settings-told-to-the-main-agent
- **WHODOES-008**: A thread made with a thinking level runs at that level from its first turn and after it is opened again. A level the model doesn't list makes no thread, and neither does `none`, which no agent offers when it opens.
  Required scenarios: starts-at-the-level
- **WHODOES-009**: The stand-in and the conversation service answer the same: each step with its suggestion and its pick, and a project that isn't theirs is not found.
  Required scenarios: contract-on-the-stand-in, contract-on-the-service, each-step-is-answered-as-it-is-kept, lost-answer, null-is-refused, the-window-reads-and-saves
- **WHODOES-010**: The project's settings list the steps only while the feature "Who does what" is on, which it is in Advanced, and never for a team's project (MACC-008). A step shows the person's last pick at once; a refused pick goes back to what is saved and says why, and one press takes every pick back.
  Required scenarios: advanced-only, the-last-pick-shows, pick-and-go-back, a-refusal-says-why, refused-pick, another-page-while-saving, unread, the-note

## What happens in which order

| At the same time | What is decided | What a person sees |
| --- | --- | --- |
| Two picks for one project | One after the other under one lock; the later one stays for its step, other steps keep theirs | Both answers list every step as kept |
| A pick while a message is being sent | The message reads the list once. A pick kept after that read goes with the next message | The main agent is told on the next turn it starts: a message sent while it works waits its turn, and carries no note |
| Another page of the settings, while a pick is being saved | The window keeps the pick and the order of saves until the settings close; a read waits for the save before it | The last pick, or why it was refused |
| A waiting note is older than a day | It ran out, so it counts as not waiting and a new one is left | One note |
| A message is retried | The turn that took the note has it; a retry leaves none | One note |
| The gateway stops after the note is kept and before the turn starts | The waiting note has the current text and goes with the next message | One note |
| Changed and changed back before the next message | Told equals current, so the waiting note is taken back | Nothing is said |
| Agents are still being looked for | The list isn't known yet, so nothing is compared | Told on a later message |

## Plan

- `nessa-conversation-core::step_agents` decides suggestions and what to say,
  over ids it knows nothing about. O(agents) for each step; at most eight agents.
- `nessa-conversation` keeps the picks behind a port, works out the answer and
  writes the text. The agents that can start are a second port, answered by the
  same listing `agents.list` gives.
- The note is the existing marked note of a conversation, of a kind this
  service judges itself.
- The level is part of what a conversation was started with, beside its role
  and its reply style.
