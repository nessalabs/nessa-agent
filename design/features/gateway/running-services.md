# Feature: See and stop what runs in a project

## User intent

Saurav, 2026-12-30: "add some developer friendly components like database browser and
postman like thing which we only load when users need and we notice it agents can
suggest that for a project build", and people "can choose to put them according to how
they want as well". On the mocks: "this looks good ofc pay attentioni to the
alignemnet and UI stuff when you code".

An agent starts a dev server and the chat moves on. The server keeps its port and its
memory, and nothing in Nessa shows it. The person finds out when the next server says
that the port is taken.

The goal is that a person sees what runs in their project, opens it, and stops it.
This is the first of the project tools. The [mock](https://claude.ai/artifact/HztUJk29V3w6pXHokrj5ft)
shows all of them. Issue: [#3292](https://github.com/nessalabs/nessa-agent/issues/3292).

## The pieces

| Piece | What it does alone |
|---|---|
| What listens | The programs of this person that listen on a port, each with its folder and start time |
| What runs in a project | Those of them whose folder is in the project or in one of its worktrees |
| Stopping one | Ends one named program and what it started, and says whether it ended |
| Something beside a chat | Shows the list next to the chat. It is there already ([companions](../agents/session-companions.md)) |

The list has no screen of its own to depend on: the phone, a plugin or an agent can ask
the same call.

## Observations and assumptions

- An agent's own process group is ended with the agent. A server that its shell started
  in another group lives on, and its parent becomes process 1. Tried on Linux on
  2026-12-30: of two servers, the one in the agent's group ended and the other kept its
  port. So neither the parent nor the group tells whose it was.
- Its folder still tells. The same try found the one that was left by its folder, and not
  a server from a folder beside it. Reading it took about 2 ms with 96 processes.
- A program that changes its folder away from the project is not found. A container's
  program has a folder of its own and is found another way, in a later step.
- A folder does not say who started the program. A person's own server in the project is
  listed too, and the list doesn't claim that an agent started it.
- What a program printed before Nessa knew it can't be read. Only a program that Nessa
  started has a log, so the log in the mock comes with the step `start`.
- A computer without IPv6 has no table for it, which is not a failure.
- Windows tells neither a folder nor a start time to `nessa-processes` today.

## Decisions

- **Look, don't remember.** Each answer is read from the computer. Nessa keeps no list
  that could disagree with what runs. Rejected: noting servers as tools start them,
  which misses what a script starts and forgets all when the gateway restarts.
- **A program is its number and its start time.** Numbers are used again. Both are
  compared right before each signal.
- **Asked to end first, then ended.** It gets 5 seconds to close by itself, as in a
  terminal when Control-C is pressed.
- **The gateway never stops itself**, what it runs on, or an agent. Those are left out of
  the list, so there is nothing to press.
- **The right to open a terminal there is the right to see and stop.** Whoever has it
  can do both by hand, so there is one rule, and Cedar keeps it.
- **Only while it is looked at.** The list is asked again while it is on screen. Nothing
  runs when it is closed.

## State and order

```mermaid
stateDiagram-v2
    [*] --> Listed: found listening in the project
    Listed --> Asked: the person presses Stop, and it is written down
    Asked --> Ended: it is gone
    Asked --> Forced: 5 seconds have passed
    Forced --> Ended: it is gone
    Forced --> StillThere: 2 more seconds have passed
    StillThere --> Asked: the person presses Stop again
    Listed --> [*]: it ended by itself
    Ended --> [*]
```

| Order | Result |
|---|---|
| It ends by itself, then Stop arrives | Answered as ended. No signal is sent |
| Its number belongs to another program by then | Answered as ended. The other is not touched |
| Stop is pressed twice, or in two windows | One stop. Both hear how it ended |
| The window closes while it is ending | It is ended all the same |
| The gateway stops while it is ending | Nothing more is sent. The next list shows whether it is there |
| It hands its port to a program it started, then ends | That one is listed under its own number |
| Another program watches it and starts it again | The answer says ended. The new one is listed under its own number |
| An older list arrives after a stop was answered | The window leaves it out |
| The project is closed to the person between list and Stop | Refused, and nothing is sent |
| The stop can't be written down | Refused, and nothing is sent |

## Requirements

- **SERVICES-001**: `services.list` names the programs of the gateway's own user that listen on a port and whose folder is in the project or one of its worktrees: name, ports, folder, start time. One program with several ports is one row. A folder that only begins with the same letters is not in the project.
  Required scenarios: in-the-project, in-a-worktree, beside-the-project, several-ports, another-user, without-ipv6
- **SERVICES-002**: The gateway, its helpers and its agents are never listed and can't be stopped by this call, also when named directly.
  Required scenarios: the-gateway, an-agent, named-directly
- **SERVICES-003**: One whose worktree belongs to no open chat is marked as left running. When the chats can't be read, none is marked.
  Required scenarios: chat-closed, chat-open, chats-unknown
- **SERVICES-004**: `services.stop` ends the program with that number and start time and what it started. It is asked first and forced after 5 seconds. The answer says ended or still there, and never ended while it runs.
  Required scenarios: ends-when-asked, forced, still-there, with-its-children, gone-already, number-used-again, stopped-twice
- **SERVICES-005**: Both calls need the right to open a terminal in that project, checked before anything is read or sent.
  Required scenarios: list-refused, stop-refused, refused-meanwhile
- **SERVICES-006**: A stop is written down before the first signal and as it ended: who, which program, which project. Without the first record nothing is sent.
  Required scenarios: on-record, no-record-no-stop
- **SERVICES-007**: Where a computer can't tell folders or ports, the list says it can't look. It never answers with an empty list instead.
  Required scenarios: cannot-look, some-unreadable
- **SERVICES-008**: Beside a chat, the list shows each program with its port, opens a page in Nessa's browser and stops it. It has a state for looking, nothing running, one, many and a failure with a way to try again, and is not offered in Simple mode.
  Required scenarios: each-state, opens-its-page, stops, late-list, not-in-simple
- **SERVICES-009** [eval]: An agent starts a server in a chat, the person sees it beside the chat, opens it, stops it, and the port is free.
  Required scenarios: seen-opened-stopped

## Who owns what

| Fact | Owner |
|---|---|
| What listens, and its folder and start time | the computer, read through a port of `nessa-processes` |
| Which folders a project has | the project and its worktrees ([chat base](chat-base.md)) |
| Whether a caller may use a project's folder | `TerminalPlaces`, with Cedar |
| Where one stop stands | the new `nessa-services-core`, without I/O |
| What stands beside a chat | `Companions` in `nessa-conversation` |

## Plan

- [ ] `rules` The states of a stop and what counts as in the project, in `nessa-services-core`, proved with Kani.
- [ ] `look` Reading ports and folders on Linux and macOS.
- [ ] `calls` The two calls, the right, and the record.
- [ ] `window` The list beside a chat, built from Nessa's components and held against the mock.
- [ ] `story` The evaluation story.

Later steps, each with a page of its own:

- `start` An agent starts a server through Nessa, in a kept terminal. That gives it a log, a restart, and a way to ask the agent about a failure.
- `containers` The project's containers in the same list.
- `tools` Which tools a project has: found, suggested once, always, off, or an app of the person's own, and where they stand.
- `keys` The names a project needs that have no value. The keys themselves are done: [named secrets](named-secrets.md) keep them, and an agent uses one without seeing it.
- Database, then API.

Looking is linear in the person's processes and their open files. A stop is linear in
what the program started.
