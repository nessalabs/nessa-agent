# Run a chat's app from its work

## User intent

Saurav, 2026-12-30, on the worktrees plan: Run shows the app beside its chat, in one place,
"so people can point at things". A chat that works in a worktree of its own changes files
the project doesn't have yet. Before adding them, the person wants to see them work, and
should not have to know a command, a folder or a port for it.

- [Issue 3405](https://github.com/nessalabs/nessa-agent/issues/3405)
- [A project's servers](../gateway/running-services.md) owns what runs and where.
- [Links pop up first](link-preview.md) owns the page beside its chat, and
  [pointing at a page](page-element.md) what can be done there.
- [Add a chat's work from the window](chat-work-card.md) owns the card the button is on.

## Observations and assumptions

- A service is known by its name, command and port. The first one of a chat is started by
  its agent, who can read how the project starts. Nessa doesn't guess a command.
- A port belongs to one program of the computer. Two chats of a project usually want the
  same one, so the second start is refused.
- The gateway raises the number of a service's run with each start. A run with a higher
  number than the one at the press is the one the press started, or a later one.
- The card isn't there while the chat works.
- The gateway says when each service was last started. The app is the one that was started
  last, of those with a port.

## Requirements

- **RUNAPP-001**: The card with a chat's work has one button for the chat's app, in Advanced mode and once the chat's services were read. It says "Open app" when a service of the chat answers on its port, "Fix app" after one that ended or didn't answer, and "Run app" otherwise.
  Required scenarios: open-when-it-answers, run-otherwise, not-in-simple-mode, not-before-it-is-known
- **RUNAPP-002**: "Open app" opens the page beside the chat. "Run app" starts the app again, or waits for the one that is starting already, and opens its page once it answers. In a browser, that page opens with a second press. When the chat has no app, the press asks its agent in a message to start one. Until that has an end, while a message to the chat is on its way, or while the app is started or stopped from the list of services, another press does nothing, the button keeps the focus, and the card says what it waits for.
  Model rules: desktop-workspace-run-app#OnePressOneThing, desktop-workspace-run-app#AsksOnce, desktop-workspace-run-app#NothingStartsMeanwhile
  Required scenarios: opens-beside-the-chat, starts-and-opens, waits-for-one-that-starts, the-last-one-started, asks-the-agent, one-message-for-two-presses, in-a-browser, stays-where-it-is, a-message-that-may-have-arrived, a-refused-message, nothing-starts-while-it-asks, started-from-the-list
- **RUNAPP-003**: When the port is taken, the same press asks the agent to start the app on another one. When the app ends, is refused or hasn't answered in a minute, the card says so in one sentence, until something answers or it is started again. After one that ended or didn't answer, the next press asks the agent to repair it, and for one that couldn't be stopped, to end it.
  Model rules: desktop-workspace-run-app#AlwaysAWayOn
  Required scenarios: its-port-is-taken, did-not-start, did-not-stop, no-answer-in-a-minute, a-late-answer, refused
- **RUNAPP-004**: What was there before the press neither opens nor fails it. A press is forgotten when the card goes, and its page doesn't replace another one the person opened since.
  Model rules: desktop-workspace-run-app#WaitsForItsPress, desktop-workspace-run-app#KeepsOtherPages
  Required scenarios: an-older-run-does-not-count, forgotten-when-the-card-goes, another-page-opened-since
- **RUNAPP-005** [eval]: In the window, a chat with a service that was stopped shows "Run app". One press starts it in the chat's worktree and opens its page beside the chat.
  Required scenarios: one-press-in-the-window

## Who owns what

| Fact | Owner |
|---|---|
| Which services a chat has, where each stands, and when it was last started | `services.list` of the gateway |
| What the window read of them, and what is being done to one | `src/desktop/services/application/service-lists.ts`, one list for a chat, shared with the list of services |
| What a press does, and what its wait means | `src/desktop/services/model/run-app.ts` |
| What this press waits for | the card, until it goes |
| The page beside the chat | the workspace's link preview |

## Plan

- [x] `model` `docs/state/tla/services/desktop/workspace/RunApp.tla` with its controls.
- [x] `unit` The two pure functions.
- [x] `component` The button on the card.
- [x] `eval` The story in the window.

## Verification

- `src/desktop/services/model/run-app.test.ts`
- `src/desktop/workspace/ui/transcript/run-app.test.tsx`
- `verification/eval/desktop/stories/run-app.ts`
