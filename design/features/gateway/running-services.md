# Feature: A project's servers, started and kept by Nessa

## User intent

Saurav, 2026-12-30: "add some developer friendly components like database browser and
postman like thing which we only load when users need and we notice it agents can
suggest that for a project build". On this plan: "all the bash in nessa would go via
shepard right? and discovering these should be aysnc and isolated in its own code and
such that nessa runs ok so we are not filling our code logic with these and if these
fail for some reason that processs should just be killed and not affect our process".
On the mocks: "pay attentioni to the alignemnet and UI stuff when you code".

An agent needs a dev server that outlives its command. Nessa's own shell ends all that a
command started, and other agents leave a server behind that nothing shows. The goal: an
agent or a person starts a server through Nessa, sees it beside the chat with its log,
opens its page, and stops it.

This is the first of the project tools. The [mock](https://claude.ai/artifact/HztUJk29V3w6pXHokrj5ft)
shows all of them. Issue: [#3292](https://github.com/nessalabs/nessa-agent/issues/3292).

## The pieces

| Piece | What it does alone |
|---|---|
| A service | A named command in a folder that Shepherd keeps running, with its log |
| The tools | An agent starts, lists, reads and stops the services of its project |
| Something beside a chat | Shows them next to the chat ([companions](../agents/session-companions.md)) |
| Looking for others | Finds servers that something else started. A program of its own, and a later step |

## Observations and assumptions

- Claude's shell commands run through Shepherd (`crates/nessa-mcp`), which ends what a
  command started when the command ends. Codex, OpenCode and Kiro run a shell of their
  own that Shepherd does not see. Read in `nessa-acp` on 2026-12-30.
- Shepherd's service mode with a kept process does what this needs: it outlives the
  gateway, is adopted by the next one, writes to a log file and is ended with its group.
  Nessa's tunnel already uses it.
- A kept process that starts another in a group of its own is not followed to it.
  Shepherd says when it could not confirm that all is gone, and so does Nessa.
- Shepherd keeps no process on Windows, so a service ends with the gateway there.
- Shepherd's log file has no limit of its own.
- After a restart of the computer nothing runs. Services are not started again by
  themselves.

## Decisions

- **Shepherd owns the process, `nessa-services` owns the service.** Nessa keeps no
  number of a process and sends no signal. Rejected: process-compose, which would be a
  second owner of running programs.
- **All of it stands in crates of its own.** The gateway's other code knows one port to
  it. A service that fails is a state of that service and nothing else.
- **No restart by itself.** One that ends says so and shows its log. A loop of crashes
  helps nobody who is changing the code. Rejected for now: Shepherd's restarts.
- **Ready means its port answers.** The agent names the port. Without one the service is
  running and never called ready.
- **A service belongs to the chat that started it**, or to the project when a person
  did. It ends when its chat is deleted, before the chat's own copy of the folder goes.
- **One task owns one service.** Start, stop, restart and what Shepherd reports pass
  through it in order. Each run has a number, and what an older run reports is dropped.
- **An agent starts one by the rule that lets it run a command in the background.** A
  person and their phone need the right to open a terminal in that project. Plugins and
  visitors of a shared chat can't. Cedar decides both.
- **The log is a file with a limit.** Past 8 MiB the older half goes.

## State and order

```mermaid
stateDiagram-v2
    [*] --> Starting: asked for, and written down
    Starting --> Running: Shepherd started it, or found it from before
    Starting --> Failed: it could not start
    Running --> Ready: its port answers
    Running --> Ended: it ended by itself
    Ready --> Ended: it ended by itself
    Running --> Stopping: asked to stop
    Ready --> Stopping: asked to stop
    Starting --> Stopping: asked to stop
    Stopping --> Stopped: Shepherd confirmed that it is gone
    Stopping --> Unconfirmed: Shepherd could not confirm it
    Unconfirmed --> Stopping: asked again
    Ended --> Starting: started again, as the next run
    Failed --> Starting: started again, as the next run
    Stopped --> Starting: started again, as the next run
    Stopped --> [*]: removed
    Ended --> [*]: removed
    Failed --> [*]: removed
```

| Order | Result |
|---|---|
| Stop arrives while it is starting | It is stopped as soon as it has started. It is never called ready |
| It ends by itself while it is asked to stop | Stopped |
| Stop is pressed twice, or in two windows | One stop. Both hear how it ended |
| The same name is started again while it runs | The one that runs is answered. No second one starts |
| The same name with another command while it runs | Refused, and it says what runs |
| The chat is deleted while one starts | It is stopped, and the deletion waits for it. Nothing starts in a chat that is being deleted |
| The gateway stops | It goes on. The next gateway takes it back under the same run |
| The gateway was killed between the record and the start | The next one finds nothing running and says ended |
| It ended while no gateway ran | The next one says ended |
| An older run reports late | Dropped |
| The start can't be written down | Refused, and nothing starts |

## Requirements

- **SERVICES-001**: Starting a service runs its command through Shepherd in the chat's folder and answers at once. It outlives the command, the turn and the gateway.
  Required scenarios: outlives-the-turn, taken-back-after-a-restart, ended-while-away, never-two-with-one-name, another-command-refused
- **SERVICES-002**: A service is called ready only when its port answers for the run that is shown. One that ends or can't start says so with the end of its log, and is not started again by itself.
  Required scenarios: ready-when-it-answers, no-port-named, ends-by-itself, cannot-start
- **SERVICES-003**: A stop answers stopped only when Shepherd confirmed that it is gone. Otherwise it says that it could not confirm it, and can be asked again.
  Required scenarios: stopped, not-confirmed, stopped-twice, stop-while-starting
- **SERVICES-004**: A deleted chat's services are stopped before its folder can go, and none starts in a chat that is being deleted.
  Required scenarios: chat-deleted, start-while-deleting
- **SERVICES-005**: An agent reaches the services of its own chat's project, a person those of projects whose terminals they may open. A plugin and a visitor reach none.
  Required scenarios: agent-in-its-project, another-project-refused, visitor-refused, plugin-refused
- **SERVICES-006**: A start and a stop are written down before they are done, and as they ended: who, which service, which run. Without the first record nothing is done. A refusal is written down too.
  Required scenarios: on-record, no-record-no-start, refusal-on-record
- **SERVICES-007**: A log is kept within its limit and read in parts. A service that fails, writes without end or can't be stopped leaves the gateway and the other services as they were.
  Required scenarios: log-within-its-limit, others-unaffected
- **SERVICES-008** [model]: However start, stop, deletion, an exit and a restart of the gateway fall together, one name never has two runs, an older run changes nothing, and none runs for a chat that is gone.
- **SERVICES-009** [provable]: The step from one state to the next is total, and follows the chart above.
- **SERVICES-010**: Beside a chat, the list shows each service with its state and port, opens its page in Nessa's browser, shows its log, stops it and starts it again. It has a state for none, one, many, one that failed and a list that can't be read, and is not offered in Simple mode.
  Required scenarios: each-state, opens-its-page, shows-its-log, stops, not-in-simple
- **SERVICES-011** [eval]: An agent starts a server in a chat. The person sees it beside the chat, opens it, stops it, and the port is free.
  Required scenarios: seen-opened-stopped

## Who owns what

| Fact | Owner |
|---|---|
| The process, its identity, its end and whether it is gone | Shepherd |
| Which services there are, and where each stands | `nessa-services`, one task for each |
| The step from one state to the next | the new `nessa-services-core`, without I/O |
| The folder of a chat, and when it goes | `nessa-conversation` and [chat base](chat-base.md) |
| Whether a person may use a project's folder | `TerminalPlaces`, with Cedar |
| Whether an agent may start one | the chat's tool admission, as for background commands |
| What stands beside a chat | `Companions`, which takes `services` as a second view of Nessa's own |

## Plan

- [ ] `rules` The states in `nessa-services-core`, the state page and its model with controls that break it.
- [ ] `keep` Running, adopting, stopping and the log, over Shepherd.
- [ ] `calls` The gateway's calls and the agent's tools beside `nessa-background`, the rights and the record.
- [ ] `window` The list beside a chat, from Nessa's components, held against the mock.
- [ ] `story` The evaluation story.

Later steps, each with a page of its own:

- `found` Servers that something else started. A separate program looks once, prints what
  it found and ends. Shepherd runs it with 2 seconds and a limit on what it may print.
  When it is late, crashes or prints nonsense it is killed, the list says that it could
  not look, and the services above are not affected. It runs only while the list is on
  screen, one at a time. Stopping what it found needs its own rules: the first draft's
  review showed that an agent, an editor or the gateway itself can be among them.
- `names` A steady address for each project and worktree instead of a port number.
- `containers` The project's containers in the same list.
- `tools` Which tools a project has: suggested once, always, off, or an app of the
  person's own, and where they stand.
- `keys` The names a project needs that have no value. [Named secrets](named-secrets.md)
  already keep the keys, and an agent uses one without seeing it.
- Database, then API.

Each call is linear in the services of one project. A chat has at most 8 that run.
