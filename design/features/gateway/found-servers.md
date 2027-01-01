# Feature: Servers that something else started

## User intent

Saurav, 2026-12-30, on finding a project's servers: "discovering these should be aysnc and
isolated in its own code and such that nessa runs ok so we are not filling our code logic with
these and if these fail for some reason that processs should just be killed and not affect our
process". He then pointed to [nessa-ports](https://github.com/nessalabs/nessa-ports). On
2027-01-01 he asked for this part to be built: "Finding servers that an agent didn't start,
using nessa-ports".

[Services](running-services.md) shows what an agent started through Nessa, and nothing else. A
server from a terminal, from an editor, or left behind by an agent's own shell keeps its port, and the
person only learns of it when the next one can't start. The goal: the Services page also
shows these, with their port, program and folder, and opens their page.

Issue: [#3462](https://github.com/nessalabs/nessa-agent/issues/3462).

## The pieces

| Piece | What it does alone |
|---|---|
| The looker | A program that looks once at which ports are listened on, and by what, tells it and ends |
| The list | `nessa-ports` takes one whole look at a time and never goes back to an older one |
| The gateway's call | Decides who may ask, runs the looker, leaves out what Nessa keeps itself |
| The page | Shows the servers under the chat's own services, and looks again while it is on screen |
| The button | Is there for a chat that has no services of its own when a server was found |

## Observations and assumptions

- `nessa-ports` holds a list and searches nothing. It wants one identity for each listener, also
  when two share a port, and a number for each look that grows. Read on 2027-01-01.
- On Linux, `/proc` says which sockets listen and which program holds one, but only for programs
  of the same person. On macOS `/usr/sbin/lsof` says the same, comes with the system, and
  has the same limit. Neither shows a server inside a container.
- A program's folder is the one it works in now. A dev server is nearly always started in the
  folder of its project, or below it.
- One server often has two listeners for one port, one for each kind of address, and some
  have several programs on the same port.
- Shepherd starts each command in a group of its own, and its leader is a child of the gateway.
  It starts a kept service in a session of its own, which its children stay in even when
  they make groups of their own.
- Codex and OpenCode run a command of their own shell in a new group, so what it leaves behind
  is not in the agent's group. What stays in the agent's group ends with the agent.
- A port that is listened on says nothing about what it speaks. A database listens too.
- Arguments of a command can hold a key.

## Decisions

- **Only the chat's own folder.** A server counts when it works in the folder that the chat works
  in, or below it. Rejected: all ports of the computer, which shows music players and other
  projects, and tells a person who was only given this project what else runs.
- **Each look is a program of its own, run through Shepherd**, as the readers of
  [databases](project-databases.md) and [requests](project-requests.md) are. It is `nessa` with another
  first word, has 5 seconds, and ends itself after them too. On macOS it runs `lsof` twice and ends each
  after 2 seconds, so none outlives it. An `lsof` that is ended says nothing.
- **All of it stands in crates of its own**: `nessa-found-servers-talk` for what the two say to each
  other, and `nessa-found-servers` for the program. The gateway's side is one file in `nessa-gateway-services`.
- **What Nessa runs is left out.** That is the gateway itself, its children, and
  every program in a group that a child of it leads: an agent, its tools, a command that still runs.
  The services it keeps are left out by their session, for every chat.
- **Nothing is asked of a server.** No connection is made to its port, so looking changes nothing
  there. So the page says that it listens, never that it answers.
- **The command is not told**, only the program's name and the folder.
- **One row for each port.** Opening one goes to `localhost`, and there is no link when the
  server listens only on another address of the computer.
- **No Stop yet.** An editor or another tool can be among them, and its work would be lost.
  It needs rules of its own.
- **`nessa-ports` decides which look counts.** Looks of several windows can overlap. Each
  takes the next number when it begins, and one that ends after a newer one answers with what
  the newer one saw. The list is kept only while a look at that folder is under way: there is
  nothing to go back to after that, and nothing old to show.
- **The page looks every 5 seconds while it is on screen**, one look after the other. The button
  looks when the chat is opened and when a turn of its agent ends, as the ones for databases and requests do.
- **A failed look takes nothing away.** What was found stays, and the page says that it couldn't look.
  The chat's own services don't wait for it and don't change.

## Where a chat can be

| The chat is | Found servers |
|---|---|
| here, in the main window | yes |
| here, in a copy of its own | yes, those of that copy |
| here, in no project | yes, for the folder it works in |
| on another machine, or in a sandbox | none, and nothing is looked for |
| of another gateway, a team's, or shared by somebody else | none, and nothing is looked for |
| in the panel, or read on a phone | none |
| on Windows | none: nothing is said |
| in Simple mode, or with Services off | no button, and nothing is looked for |

## State and order

```mermaid
stateDiagram-v2
    [*] --> Looking: opened
    Looking --> Found: servers, or none
    Looking --> CouldNotLook: late, crashed or refused
    Found --> Looking: 5 seconds later, or a turn ended
    CouldNotLook --> Looking: 5 seconds later, Try again, or a turn ended
```

What was found stays on screen while the page looks again. The gateway's side is on its
[state page](../../../docs/state/services/gateway/found-servers.md).

| Order | Result |
|---|---|
| A server starts right after a look | The next look shows it |
| Two windows look at once, and the older look ends last | Both get what the newer one saw |
| The newer look fails | The older one's answer counts |
| A look fails while another goes on | Only the one that failed is refused |
| Six looks at once | Five run, and the next one waits for a place, and only then its right and folder are asked |
| The window closes, or the chat is left | The look ends within its time and changes nothing |
| The program ends while it is looked at | It is left out |
| A kept service starts while a look runs | It is left out: what Nessa keeps is asked after the look |
| The gateway just came back and has not taken a kept service back yet | It can be among them until the next look |
| Nessa could not open its services in this run | The page says so and still shows what was found. One kept from an earlier run can be among them |
| The gateway stops while a look runs | Shepherd ends it |
| The gateway is killed while a look runs | The looker ends itself |

## Requirements

- **FOUNDSERVER-001**: A look gives every program of the person that listens on a TCP port of this computer and works in the folder or below it, with its name, the folder below and its address. One in a folder that only begins with the same letters is no part of it. A program that can't be read or ends meanwhile is left out, and the rest is not lost for it.
  Required scenarios: in-the-folder, below-it, next-to-it-left-out, through-a-link, nothing-listens, as-macos-tells-it, odd-names
- **FOUNDSERVER-002**: What Nessa runs is left out: the gateway, its children, the groups they lead, and the services it keeps. A server that an agent's own shell left behind is shown.
  Required scenarios: gateway-left-out, agent-left-out, kept-left-out, kept-while-it-looked, left-behind-shown
- **FOUNDSERVER-003**: Each port is told once, in order, with whether `localhost` reaches it, at most 32, and it says when there are more.
  Required scenarios: one-port-two-addresses, several-programs-on-a-port, other-address, too-many
- **FOUNDSERVER-004**: A looker that is late, crashes, floods or prints nonsense is ended, that one look is refused, and the next one works. One more than five waits. The chat's own services are listed all the same.
  Required scenarios: late, crash, flood, nonsense, ends-by-itself, a-sixth-waits, own-services-go-on
- **FOUNDSERVER-005**: A person reaches this for chats in projects whose terminals they may open. A chat elsewhere, a visitor and a plugin reach none.
  Required scenarios: person-in-a-project, visitor-refused, plugin-refused, elsewhere-refused, taken-away-while-it-waited
- **FOUNDSERVER-006**: Looking makes no connection to a server, and no command line is told.
  Required scenarios: no-connection, no-command
- **FOUNDSERVER-007** [model]: However looks begin, end and fail together, no answer is older than the look that was asked for, none comes from an earlier look than one given before, and nothing is kept once no look is under way.
  Model rules: gateway-found-servers#NotOlderThanAsked, gateway-found-servers#NeverBack, gateway-found-servers#NothingIsKept
- **FOUNDSERVER-008**: The gateway follows that order with the real list: the older look that ends last answers with the newer one.
  Required scenarios: older-ends-last, newer-fails, nothing-kept
- **FOUNDSERVER-009**: The Services page shows found servers under the chat's own, each with its program, folder and port, and opens its page. It says when it couldn't look, and keeps what it knew. It looks again while it is on screen, and not when it isn't.
  Required scenarios: each-state, opens-its-page, not-on-localhost, failed-look-keeps, own-services-go-on, looks-again, stops-looking
- **FOUNDSERVER-010**: The Services button is there when a server was found, also one that began during a turn, and not in Simple mode. Nothing is looked for when the button may not show.
  Required scenarios: found-only, made-during-the-chat, not-in-simple, only-own-chats-here
- **FOUNDSERVER-011** [eval]: A server that Nessa did not start runs in the project's folder. The person finds it beside the chat, opens its page, and it goes from the list when it ends.
  Required scenarios: found-opened-gone

## Who owns what

| Fact | Owner |
|---|---|
| Which ports are listened on, and by what | the operating system. Nobody keeps a copy |
| Which listeners belong to a folder, and which are Nessa's | `nessa-found-servers`, without I/O in `mine.rs` |
| Which look counts | `nessa-ports` |
| Which programs Nessa keeps | Shepherd, told by `nessa-services` |
| How much a question and an answer can hold | `nessa-found-servers-talk`. A test holds the contract to it |
| Whether a person may look, and in which folder | the chats' `terminal_place`, with Cedar |
| The running looker and its end | Shepherd, through `nessa-gateway-readers` |
| What was found for a chat, for the button and the page | `src/desktop/services/application/found-servers.ts` |

## Plan

- [x] `model` The state page and its model, with controls that break it.
- [x] `looker` The program, on Linux and macOS.
- [x] `call` The gateway's call, with the list of `nessa-ports`, its rights and limits.
- [x] `page` The servers on the Services page, and the button.
- [x] `story` The evaluation story.

Later steps:

- `stop` Stopping one, with rules for what may be stopped and a question before it.
- `agents` Telling an agent what holds a port it wants.
- `containers` The project's containers in the same list.
- `names` A steady address for each project instead of a port number.

A look is linear in the programs of the person and in the sockets that the ones in the folder hold.
