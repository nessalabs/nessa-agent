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
command started, and other agents leave a server behind that nothing shows. The goal: an agent
starts a server through Nessa, and the person sees it beside the chat with its log, opens
its page, stops it and starts it again.

This is the first of the project tools. The [mock](https://claude.ai/artifact/HztUJk29V3w6pXHokrj5ft)
shows all of them. Issue: [#3292](https://github.com/nessalabs/nessa-agent/issues/3292).

## The pieces

| Piece | What it does alone |
|---|---|
| A service | A named command in a folder that Shepherd keeps running, with its log |
| The tools | An agent starts, lists, reads and stops the services of its own chat |
| Something beside a chat | Shows them next to the chat ([companions](../agents/session-companions.md)) |
| Looking for others | Finds servers that something else started. A program of its own, and a later step |

## Observations and assumptions

- Claude's shell commands run through Shepherd (`crates/nessa-mcp`), which ends what a
  command started when the command ends. Codex, OpenCode and Kiro run a shell of their
  own that Shepherd does not see. Read in `nessa-acp` on 2026-12-30.
- Shepherd's kept processes do what this needs: one outlives the gateway, is found by its
  name by the next one, writes to a log file and is ended with its group. Its service mode
  does not fit: it starts again what died while the gateway was away, and ends a server
  that is slow to answer or whose environment changed.
- Shepherd writes its record before a program may run, so one that runs is always found.
- A kept process that starts another in a group of its own is not followed to it. When the
  program is gone and others of its group are not, Shepherd says so once and lets go of the
  record. Asking again can't reach them.
- Shepherd's record holds the whole command, in a file only the person can read.
- Shepherd keeps no process on Windows.
- Under systemd, stopping the gateway's own unit ends all it started, services too. The
  tunnel has the same limit.
- A program holds its log open for as long as it runs, so a log can't be exchanged under
  it. Cutting it while the program writes can lose lines. Tried on 2026-12-30.
- A port that answers does not say which program answered.
- After a restart of the computer nothing runs. Services are not started again by
  themselves.

## Decisions

- **Shepherd owns the process, `nessa-services` owns the service.** Nessa sends no signal
  of its own. Rejected: process-compose, which would be a second owner of running programs.
- **All of it stands in crates of its own.** The gateway's other code knows one port to
  it. A service that fails is a state of that service and nothing else.
- **No restart by itself.** One that ends says so and shows its log. A loop of crashes
  helps nobody who is changing the code.
- **A service belongs to the chat whose agent started it.** Its name is unique there. It
  ends when the chat is deleted, before the chat's own copy of the folder goes. A person
  starts again what an agent started; a first start by a person is a later step.
- **The wish to stop is kept.** It is saved before anything is ended, and the next gateway
  carries it out.
- **What is left over is said, not hidden.** A program that is gone but left others behind
  is stopped, with a note that something it started may still run, and whether the port
  still answers. It doesn't hold up deleting the chat. One that itself still runs does.
- **Its port must be free at the start.** If something answers there already, the start is
  refused. After that, "answers" is all that is said about the port.
- **One task owns one service.** Start, stop and what Shepherd reports pass through it in
  order. Each run has a number, and what an older run reports is dropped.
- **An agent starts one by the rule that lets it run a command in the background**, which
  covers its own chat only. A person and their phone need the right to open a terminal in
  that project. Plugins and visitors of a shared chat can't. Cedar decides each.
- **The environment is that of a background command.** Nothing else is passed on. Agents
  are told not to put a key in a command, and commands stay out of the gateway's own log.
- **A log for each run, with a limit.** It is looked at every 5 seconds. Past 8 MiB the
  older half goes, and a line marks the cut.
- **Only on this computer.** A chat whose folder is elsewhere is refused, and so is
  Windows for now.

- **A chat with a running service doesn't move.** Its folder and its servers are here, so
  the move is refused until they are stopped, as it is while the chat is at work. What is
  over stays listed here and is not started again while the chat is away. Whether a chat
  is here is asked at the start itself, in the order of starts. A chat that was handed over
  and is taken back can't refuse to go, so its services here are ended, and asked again
  until they are.
- **A stop is answered within 20 seconds.** When nothing can be learned of the program by
  then, the answer is that it still runs. The wish stays, and is carried out when Shepherd
  can be asked again.

## Where a chat can be

| The chat is | List and log | Stop and remove | Start |
|---|---|---|---|
| here | yes | yes | yes |
| on its way to another machine | yes | yes | refused |
| on another machine, or in a sandbox | what was left here, all over | remove | refused |
| of another gateway of this window | as that gateway answers | as that gateway answers | as that gateway answers |
| being deleted | yes, until they are gone | yes | refused |
| deleted | none. The next gateway ends any it still finds | none | refused |

A chat of another gateway opens a service's page through the preview of that gateway, as
any other local page of that chat does.

## What reaches it

| Who | How |
|---|---|
| The chat's agent | The `nessa-services` tools: `start` (name, command, port), `list`, `read_log`, `stop`, `remove` |
| A person's window or phone | `services.list`, `services.start` (start one again), `services.stop`, `services.remove`, `services.getLog` |

The calls are not offered to the CLI or to other apps' tools: a person there has a terminal.

## State and order

```mermaid
stateDiagram-v2
    [*] --> Starting: asked for, and written down
    Starting --> Running: Shepherd started it
    Starting --> Failed: it could not start
    Running --> Answering: its port answers
    Running --> Ended: it ended by itself
    Answering --> Running: its port stopped answering
    Starting --> Ended: it ended before it was seen to run
    Answering --> Ended: it ended by itself
    Running --> Stopping: asked to stop
    Answering --> Stopping: asked to stop
    Starting --> Stopping: asked to stop
    Stopping --> Stopped: the program is gone, or never started
    Stopping --> StillRunning: it did not end in time
    StillRunning --> Stopping: asked again
    StillRunning --> Stopped: the program is gone
    Ended --> Starting: started again, as the next run
    Failed --> Starting: started again, as the next run
    Stopped --> Starting: started again, as the next run
```

`Stopped` and `Ended` also say whether anything may be left over. A service leaves the
list when a person or its agent removes it, or with its chat. The model is on the
[state page](../../../docs/state/services/gateway/project-services.md).

| Order | Result |
|---|---|
| Stop arrives while it is starting | It is ended as soon as it has started, or never starts |
| The same name is started while it is being stopped | Refused, and it says that it is stopping |
| It ends by itself while it is asked to stop | Stopped |
| Stop is pressed twice, or in two windows | One stop. Both hear how it ended |
| The same name is started again while it runs | The one that runs is answered. No second one starts |
| The same name with another command while it runs | Refused, and it says what runs |
| The chat is deleted while one starts | It is ended, and the deletion waits for it. Nothing starts in a chat that is being deleted |
| The gateway stops | It goes on. The next gateway takes it back under the same run |
| The gateway was killed before the program could run | The next one finds nothing and says ended |
| The gateway was killed while it was stopping one | The next one ends it |
| It ended while no gateway ran | The next one says ended, and that something may be left over |
| Two gateways overlap in an update | The next one waits for the name and tries again. It never says ended meanwhile |
| One is stopped, ended, started again or removed by the old gateway while the next one waits | Each saves only over what it last saw. The next one goes by what is saved, both when it is asked something and once it has the program |
| The old gateway writes an end late, after the next one started the service again | The late write is dropped |
| What was saved can't be read then | It is read again until it can be, and nothing is decided meanwhile |
| An older run reports late | Dropped |
| The chat is moved while one runs | The move is refused, and says why |
| A chat handed to this computer is taken back while one runs | It is ended here |
| One is started while the chat is moving | Refused |
| Shepherd can't be asked while a stop waits | After 20 seconds: it still runs. The stop is carried out later |
| The start can't be written down | Refused, and nothing starts |
| The end can't be written down | The program is gone, and the stop says that this is not written down yet. It is tried again, and comes before the next start or removal |

## Requirements

- **SERVICES-001**: Starting a service runs its command through Shepherd in the chat's folder and answers at once. It outlives the command, the turn and a restart of the gateway. A chat has one of each name and at most 8 that run.
  Required scenarios: outlives-the-turn, taken-back-after-a-restart, ended-while-away, never-two-with-one-name, another-command-refused, a-ninth-refused, cloud-chat-refused
- **SERVICES-002**: A start is refused when its port answers already. After it, the service says whether its port answers. One that ends or can't start says so with the end of its log, and is not started again by itself.
  Required scenarios: port-already-taken, port-answers, no-port-named, slow-to-answer, ends-by-itself, cannot-start
- **SERVICES-003**: A stop answers stopped only when the program is gone, and says when something it started may be left. One that did not end in time says that it still runs, and can be asked again. A stop asked of either gateway in an update is carried out.
  Required scenarios: a-stop-saved-while-the-next-gateway-waited, a-stop-asked-of-the-gateway-that-waits, a-stop-of-a-run-the-old-gateway-started-meanwhile, a-stop-of-what-the-old-gateway-removed-meanwhile, ended-or-removed-while-the-next-gateway-waited, a-stop-nobody-can-carry-out-is-answered, stopped, left-over-after-stop, still-running, stopped-twice, stop-while-starting, killed-while-stopping
- **SERVICES-004**: A deleted chat's services are ended before its folder can go, and none starts in a chat that is being deleted. One that still runs holds the deletion back. Something left over does not.
  Required scenarios: chat-deleted, start-while-deleting, still-running-holds-it, left-over-does-not
- **SERVICES-005**: An agent reaches the services of its own chat, a person those of chats in projects whose terminals they may open. A plugin and a visitor reach none.
  Required scenarios: agent-in-its-chat, another-chats-service-refused, person-in-a-project, visitor-refused, plugin-refused
- **SERVICES-006**: A start and a stop are written down before they are done, and as they ended: who, which service, which run. Without the first record nothing is done. A stop is not answered as stopped before its end is written down, and an end that can't be written is kept and written later, once, in order and with the time it happened. A gateway never saves over what it has not seen. A refusal is written down too.
  Required scenarios: on-record, no-record-no-start, refusal-on-record, an-end-that-cannot-be-written-yet, an-unwritten-end-comes-before-the-next-start, a-row-that-cannot-be-read-is-read-again, a-late-retry-never-undoes-what-came-after, a-row-saved-by-another-is-not-overwritten, an-entry-says-when-it-happened
- **SERVICES-007**: Each run has its own log, read in parts and cut when it is past its limit, with a line that marks the cut. It is looked at once more when the run ends. While one service writes without end or can't be ended, another can be started, read and stopped.
  Required scenarios: log-cut-and-marked, cut-once-more-at-the-end, a-log-for-each-run, others-go-on
- **SERVICES-008** [model]: However start, stop, deletion, an exit and a restart of the gateway fall together, one name never has two programs, nothing runs that is shown as over, a wish to stop is never lost, none is answered as stopped before that is saved, an end that is saved is never undone, and nothing runs for a chat that is gone.
  Model rules: gateway-project-services#OneProgram, gateway-project-services#OverIsOver, gateway-project-services#StopIsKept, gateway-project-services#StoppedIsWritten, gateway-project-services#EndedStaysEnded, gateway-project-services#NoneAfterTheChat
- **SERVICES-009** [provable]: The step from one state to the next follows the chart, and a report of an older run changes nothing.
- **SERVICES-010**: Beside a chat, the list shows each service with its state and port, opens its page in Nessa's browser, shows its log, stops it and starts it again. It has a state for one, many, one that failed and a list that can't be read, which it reads again by itself until it gets an answer. Nessa puts it there while the chat has services, also after a restart, and not in Simple mode.
  Required scenarios: each-state, opens-its-page, shows-its-log, stops, reads-again, there-after-a-restart, not-in-simple
- **SERVICES-011** [eval]: An agent starts a server in a chat. The person sees it beside the chat, opens it, stops it, and the port is free.
  Required scenarios: seen-opened-stopped

- **SERVICES-012**: A chat leaves this machine only when none of its services runs, and none starts for it while it leaves or is away.
  Required scenarios: a-chat-stays-while-its-server-runs, nothing-starts-while-its-chat-moves, none-starts-again-for-a-chat-that-left, what-ran-for-a-chat-that-left-ends, a-chat-that-was-taken-back-ends-its-servers

## Who owns what

| Fact | Owner |
|---|---|
| The process, its identity, its end and whether it is gone | Shepherd |
| Which services there are, and where each stands | `nessa-services`, one task for each |
| The step from one state to the next | the new `nessa-services-core`, without I/O |
| The folder of a chat, and when it goes | `nessa-conversation` and [chat base](chat-base.md) |
| Whether a person may use a project's folder | `TerminalPlaces`, with Cedar |
| Whether an agent may start one | the chat's tool admission, as for background commands |
| What stands beside a chat | [companions](../agents/session-companions.md), which add `services` when the chat is read |

## Plan

- [x] `rules` The states in `nessa-services-core`, the state page and its model with controls that break it.
- [x] `keep` Running, adopting, stopping and the log, over Shepherd.
- [x] `calls` The gateway's calls and the agent's tools beside `nessa-background`, the rights and the record.
- [x] `window` The list beside a chat, from Nessa's components, held against the mock.
- [x] `story` The evaluation story.

Later steps, each with a page of its own:

- `found` Servers that something else started. A separate program looks once, prints what
  it found and ends. Shepherd runs it with 2 seconds and a limit on what it may print.
  When it is late, crashes or prints nonsense it is killed, the list says that it could
  not look, and the services above are not affected. It runs only while the list is on
  screen, one at a time. Stopping what it found needs its own rules: the first draft's
  review showed that an agent, an editor or the gateway itself can be among them.
- `person` A person starts one, for a project instead of a chat, with a key by its name.
- `names` A steady address for each project and worktree instead of a port number.
- `containers` The project's containers in the same list.
- `tools` Which tools a project has: suggested once, always, off, or an app of the
  person's own, and where they stand.
- `keys` The names a project needs that have no value. [Named secrets](named-secrets.md)
  already keep the keys, and an agent uses one without seeing it.
- Database, then API.

Each call is linear in the services of one chat. The state that `nessa-background` keeps
for a stop while starting, its admission and its place in a chat's deletion are used again,
and so is the way it builds a command. Its runner is not: it ends with the gateway.
