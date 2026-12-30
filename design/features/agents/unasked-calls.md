# Nessa's own harmless calls don't ask

## User intent

"Set me a timer" should set a timer. An agent program that asks before every tool
call puts a permission question in front of things a person has just asked for and
can undo with one click. Those calls go through. Everything that sends, changes
or deletes something still asks.

Tracking issue: `#3269`. The
[state page](../../../docs/state/services/sdk/own-calls-that-do-not-ask.md) owns the
chart and the model.

## Observations and assumptions

- Claude in the Ask preset asks about every connected tool, and Nessa's own tools
  are connected tools.
- Nessa knows which server and tool a call is for, and the names of its arguments,
  from the call itself and never from the title an agent writes. It holds only for
  an agent whose session servers win over a server of the same name in its own files.
- A turn is the owner's own when a person sent the message that started it. A
  schedule, a workflow, an app, an event, a helper and another agent also start
  turns in the owner's chats, with nobody there.
- A message for later comes back to the same chat as a turn of its own.
- A chat's own history is [REVIEW-011](reviews-and-questions.md): one Nessa rule
  answers both, and this file owns only the calls below.

## Requirements

- **OWNCALL-001**: In a turn the owner's own message started, these go through with no question: a single message for later to this chat, the list of schedules, the list of bookmarks, asking the person for a key in the chat ([CHATSECRET-001](../gateway/chat-secrets.md)), and reading or moving Nessa's windows, panels and panes. The answer is recorded as Nessa's rule `nessa.harmless`.
  Required scenarios: harmless-calls-in-the-owners-turn
- **OWNCALL-002**: A message for later still asks when it repeats, goes to another chat, changes a schedule, or carries an argument Nessa doesn't know. So does any call whose arguments can't be read, any other tool, and a tool of the same name on another server.
  Required scenarios: what-still-asks
- **OWNCALL-003**: The same calls ask as before in a turn nobody was there to start: a schedule, a workflow, an event, an app, a helper, another agent, or a person the chat is shared with.
  Required scenarios: only-the-owners-own-message, only-a-message-the-owner-sent-starts-an-attended-turn, unattended-turn-asks
- **OWNCALL-004**: A person's own "never" for the tool in that project comes first.
  Required scenarios: a-saved-never-wins
- **OWNCALL-005** [model]: In every order of messages, calls, answers and schedules that come due, a message for later is made without asking only in a turn the owner's own message started, so nothing keeps itself going unasked, and never over a saved "never".
  Model rules: sdk-own-calls-that-do-not-ask#UnaskedOnlyWhenAttended, sdk-own-calls-that-do-not-ask#NeverWins, sdk-own-calls-that-do-not-ask#NoChainByItself

## Plan

- [x] `policy` One Cedar rule set for Nessa's own calls, with the history read in it.
- [x] `turns` Whose turn it is, told by what started it.
- [x] `eval` A timer set with nobody answering, and the turn it starts asking before it sets another.
