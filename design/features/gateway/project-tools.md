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
  Required scenarios: a-gateway-without-chats-has-no-tools, a-project-not-found, a-project-shows-both-levels-and-its-suggestion, contract-on-the-service, contract-on-the-stand-in, every-tool-and-way-is-answered-as-it-is-kept, kept-for-each-person-and-gone-with-the-project, a-chat-on-another-computer
- **PROJTOOLS-002**: A choice is written down with who made it before it is made, and as it ended. Without the first record nothing changes.
  Required scenarios: a-change-names-the-person-and-the-request, a-choice-that-cannot-be-recorded-is-not-kept, a-lost-answer-says-it-may-have-happened, what-became-of-the-tools-is-told
- **PROJTOOLS-003**: The window looks for what a tool would show only when its way is not Off and the window is in Advanced mode. Always shows the button of a tool that has nothing yet, in a chat where that tool can work. While the choice isn't read yet, or can't be, no button of a tool shows, and the window reads again when the gateway answers. In a project that isn't the person's own, what they chose for all projects counts, and the project's Tools page says that they can't choose there. When a tool is turned off, a page of it that is open closes. API looks for itself at the ports of the chat's services, also with Services off. With Services off, the window also looks for no servers that something else started ([FOUNDSERVER-010](found-servers.md)).
  Required scenarios: a-project-of-someone-else, always-with-nothing, closes-an-open-page, found-servers-of-a-tool-that-is-off, not-read-yet, not-where-it-cannot-work, off-is-never-looked-for, when-it-helps, simple-mode-has-none
- **PROJTOOLS-004**: An agent isn't told about a tool that is Off for the person whose chat it is. With Services off the chat has no service tools, with Database off no database tools, and with API off nothing says to write requests. An agent that heard of one before can't start a service or read a database any more. It can still list, read and stop services that run, so that turning Services off leaves nothing behind that only the person can end. Keys off changes only the page: an agent asks for a key in the chat, as in Simple mode. When the choice can't be read, the tools are told and the call is refused.
  Model rules: gateway-project-tools#NeverNamesWhatIsOff
  Required scenarios: a-choice-that-cannot-be-read-is-told-and-refused, an-agent-hears-of-requests-only-where-the-person-sees-them, databases-that-are-off-are-not-told-and-not-read, services-that-are-off-are-not-told-and-not-started, turned-off-starts-nothing-and-still-stops-what-runs
- **PROJTOOLS-005**: An agent can suggest tools for the project of its chat, in a turn the person started. It names tools that are When it helps and says why in a few words. Nessa shows one card in the chat and the person is asked once for each project, whichever chat asks. It can't suggest when the person turned suggestions off, when this project was asked already, in a chat in no project, in a project of a team, on a computer where the project wasn't made, or when no tool is left to suggest. Then the agent isn't told that it can.
  Model rules: gateway-project-tools#AskedOnce, gateway-project-tools#NeverNamesWhatIsOff, gateway-project-tools#NotWhenTurnedOff
  Required scenarios: a-team-is-not-asked, an-agent-does-not-suggest-when-that-is-off, an-agent-hears-only-of-what-it-may-suggest, an-agent-shows-one-card-for-a-project, an-agent-suggests-only-what-the-person-left-open, only-in-a-project-of-the-person-and-in-their-turn, only-where-the-project-was-made, two-chats-at-once-show-one-card
- **PROJTOOLS-006**: The person answers a card with the tools they want, or with Not now. The tools become Always in this project and the card is answered in one step, or nothing changes. Only an open card of this project can be answered, once, and only with tools it names. The agent gets no turn for it. The page of the first added tool opens, unless the person went to another chat or page before the answer came.
  Model rules: gateway-project-tools#AnswerIsWhole, gateway-project-tools#OnlyThePersonChooses
  Required scenarios: a-card-is-answered-once, a-request-that-makes-no-sense-changes-nothing, an-answer-is-kept-whole-or-not-at-all, not-now-is-for-good, only-the-person-settles-the-card, the-person-adds-what-they-want-once, adds-what-was-picked, all-or-nothing, answered-once, not-now, opens-only-where-it-was-pressed
- **PROJTOOLS-007** [model]: A gateway that stops while it shows a card loses nothing: the card can be answered when it was shown, and the project can be asked when it was not. A card that is in the chat and couldn't be saved yet can be answered, and the project can still be asked.
  Model rules: gateway-project-tools#CanStillAsk, gateway-project-tools#OneCardToAnswer
  Required scenarios: a-card-a-stopped-gateway-was-showing-can-be-answered-or-replaced, a-card-that-could-not-be-shown-leaves-the-project-open, a-card-that-is-shown-and-not-saved-can-be-answered
- **PROJTOOLS-008**: Settings has a page Tools with each tool and its usual way, and a switch "Let agents suggest tools". A project's settings have the same tools, where the first choice is "Same as Settings". Both only in Advanced mode. A choice shows at once. When it couldn't be kept, the page shows what is kept and says so. An answer that is older than a later choice changes nothing.
  Required scenarios: a-project-page, an-older-answer, could-not-be-kept, simple-mode-has-none, the-page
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
