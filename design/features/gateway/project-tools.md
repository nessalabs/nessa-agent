# Feature: Choosing which tools show

## User intent

Saurav, 2026-12-30: developer tools that load only when they are needed, that agents can
suggest for a project, and that people can choose and place the way they want. On 2027-01-01
he asked to build the choosing and the suggesting. The mock he looked at has the three ways,
one suggestion for each project, and no tools in Simple mode. He has not said yes to those
details one by one.

## Words

A **tool** is one of the four pages beside a chat: Services, Keys, Database and API. Its
**way** is one of:

- **When it helps**: its button shows when Nessa finds something for it. The usual way.
- **Always**: its button shows also when there is nothing to show yet.
- **Off**: it never shows.

## Requirements

- **PROJTOOLS-001**: A person chooses a way for each tool: one for all their projects, and one for a project that goes before it. Without a choice a tool is When it helps. The choice is the person's own, kept by the gateway, and the same in every window. What a project had goes with the project. A project that is on several computers has its own choice where it was made. On another computer its chats follow what Settings has for that computer.
  Required scenarios: the-usual-way, a-project-has-its-own, back-to-the-usual-way, another-person-has-their-own, kept-after-a-restart, goes-with-the-project, over-the-gateway, a-chat-on-another-computer
- **PROJTOOLS-002**: A choice is written down with who made it before it is made, and as it ended. Without the first record nothing changes.
  Required scenarios: the-change-is-written-down, no-record-no-change
- **PROJTOOLS-003**: The window looks for what a tool would show only when its way is not Off and the window is in Advanced mode. Always shows the button of a tool that has nothing yet, in a chat where that tool can work. While the choice isn't read yet, or can't be, no button of a tool shows, and the window reads again when the gateway answers. In a project that isn't the person's own, what they chose for all projects counts. When a tool is turned off, a page of it that is open closes. API looks for itself at the ports of the chat's services, also with Services off.
  Required scenarios: when-it-helps, always-with-nothing, off-is-never-looked-for, simple-mode-has-none, not-where-it-cannot-work, not-read-yet, closes-an-open-page, a-project-of-someone-else
- **PROJTOOLS-004**: An agent isn't told about a tool that is Off for the person whose chat it is. With Services off the chat has no service tools, with Database off no database tools, and with API off nothing says to write requests. An agent that heard of one before can't start a service or read a database any more. It can still list, read and stop services that run, so that turning Services off leaves nothing behind that only the person can end. Keys off changes only the page: an agent asks for a key in the chat, as in Simple mode. When the choice can't be read, the tools are told and the call is refused.
  Model rules: gateway-project-tools#NeverNamesWhatIsOff
  Required scenarios: services-off, database-off, api-off, turned-off-in-the-middle, stops-what-runs, keys-off-still-asks, cannot-be-read
- **PROJTOOLS-005**: An agent can suggest tools for the project of its chat, in a turn the person started. It names tools that are When it helps and says why in a few words. Nessa shows one card in the chat and the person is asked once for each project, whichever chat asks. It can't suggest when the person turned suggestions off, when this project was asked already, in a chat in no project, in a project of a team, on a computer where the project wasn't made, or when no tool is left to suggest. Then the agent isn't told that it can.
  Model rules: gateway-project-tools#AskedOnce, gateway-project-tools#NeverNamesWhatIsOff, gateway-project-tools#NotWhenTurnedOff
  Required scenarios: shows-a-card, once-for-a-project, two-chats-at-once, suggestions-off, nothing-left, no-project, a-team-project, where-it-was-made, only-what-helps
- **PROJTOOLS-006**: The person answers a card with the tools they want, or with Not now. The tools become Always in this project and the card is answered in one step, or nothing changes. Only an open card of this project can be answered, once, and only with tools it names. The agent gets no turn for it.
  Model rules: gateway-project-tools#AnswerIsWhole, gateway-project-tools#OnlyThePersonChooses
  Required scenarios: adds-what-was-picked, not-now, answered-once, only-what-it-names, all-or-nothing, no-turn
- **PROJTOOLS-007** [model]: A gateway that stops while it shows a card loses nothing: the card can be answered when it was shown, and the project can be asked when it was not. A card that is in the chat and couldn't be saved yet is the one to answer.
  Model rules: gateway-project-tools#CanStillAsk, gateway-project-tools#OneCardToAnswer
  Required scenarios: stopped-before-the-card, a-card-that-could-not-be-shown, shown-and-not-saved
- **PROJTOOLS-008**: Settings has a page Tools with each tool and its usual way, and a switch "Let agents suggest tools". A project's settings have the same tools, where the first choice is "Same as Settings". Both only in Advanced mode. A choice shows at once. When it couldn't be kept, the page shows what is kept and says so. An answer that is older than a later choice changes nothing.
  Required scenarios: the-page, a-project-page, simple-mode-has-none, could-not-be-kept, an-older-answer
- **PROJTOOLS-009** [eval]: An agent suggests Services and Database in a project. The person takes one away and adds the other. Its page opens, its button stays, and another chat of the project can't suggest again.
  Required scenarios: suggested-and-added, off-for-an-agent

## Who owns what

| Fact | Owner |
|---|---|
| The way of each tool, and whether a project was asked | `nessa-conversation`, in the store that keeps the person's other choices for a project |
| Which way goes before the other | `ToolSettings` there, with the same rule as the reply style |
| What an agent is told and may call | each built-in server, which asks that owner when its tools are listed and again at the call |
| The card in the chat | the chat's views. They say what was suggested, not how it was answered |
| How the card was answered | the gateway's record of the suggestion |
| Simple or Advanced | the window, as before |
| Which buttons stand beside a chat | the window, from the way and what each tool finds |

The four switches the window had for these tools are gone.

## Plan

One table keeps the ways of a person, for a project or for all. Another keeps for each project
which card was shown, with which tools, and where it stands: `showing`, `open`,
`added` or `not_now`. A card is claimed as `showing`, drawn, and then `open`. All of it and each
choice go through one lock, so nothing falls between. A row that says `showing` while nobody
holds the lock was left by a gateway that stopped, and the next suggestion may take its place.

The list of tools an agent gets was the same for every chat. Now a server is asked for the
tools of one chat. Agents read that list when a chat opens, so a choice reaches a chat that is
open only through the call.

The card is a view of a new kind, `tools`, without buttons of its own. The window compares it
with the record. A card that isn't the one on record is an old one and can't be answered.

Each read is one lookup by key, O(tools), and there are four.

Later steps: another app instead of a page of Nessa, where the tools stand and in which order,
and tools from plugins.

## Verification

- The model: `docs/state/tla/services/gateway/ProjectTools.tla`.
- PROJTOOLS-001, 002, 005, 006 and 007: `crates/nessa-agent-tools/tests/conversation/suggested_tools.rs`
  and `crates/nessa-conversation-stores/tests/conversation/channel_store.rs`.
- PROJTOOLS-004: `crates/nessa-gateway-services`, `crates/nessa-gateway-databases` and `crates/nessa-agent-tools`.
- PROJTOOLS-003 and 008: tests beside `src/desktop/tools` and the composer.
- The gateway's calls: `crates/nessa-gateway-project-tools/tests`.
- PROJTOOLS-009: `agent-suggests-tools.ts` and `agent-without-services.ts` in
  `verification/eval/desktop/stories`.
