# One chat core for the window and the panel

## User intent

Saurav, 2027-01-01, about the Nessa window and the menu-bar panel: "we are now
maintaining 2 code for panel and the chat and these can drift apart really fast
so how can we consolidate these core logic of behaviour together?" Then: "find
out how we can consolidate that logic and ensure that it works for nessa window
and we can easily port that to the panel". Saurav chose to start with changing
models.

Tracking issue: `#3497`.

## Observations and assumptions

- The window and the panel are two apps with a store each. They share code, not
  live state. What a chat runs on is the gateway's to say.
- `src/chat-core` holds how a chat behaves, as plain functions. It knows no pane,
  tab, store or screen. Each app gives it what it holds and does what it answers.
- What a person sees of a model change is [agent choice](agent-choice.md)'s
  (AGENTSEL-002 to 005). How the gateway settles one is
  [conversation handoffs](../../../docs/design/conversation-handoffs.md)'s.

## Scope

| In this feature | Later, each on its own |
| --- | --- |
| Changing the model of a chat | Changing its access |
| Asking the gateway for the change | Sending, the messages that wait, one adapter for both apps |

## Who owns what

| Fact | Owner |
| --- | --- |
| The model a chat runs on | The gateway |
| What a message needs before it goes: nothing, a change, to wait, or to stop | `planModelChange` and `mayChangeModel` in `src/chat-core/model/model-change.ts` |
| The order of a change, and when it is let go | `makeModelChange` in `src/chat-core/application/make-model-change.ts` |
| What a refused change says | `modelRefusalText` in `src/chat-core/model/model-refusal.ts` |
| Which call changes the model, and what its answer means | `askForModel` in `src/chat-core/adapters/ask-for-model.ts` |
| The staged pick, the change on its way and the messages that wait | Each app's store |

## What can happen at each wait

| Wait | The message or the change is replaced | The answer is lost | It is refused |
| --- | --- | --- | --- |
| The gateway is asked | The answer is dropped and nothing is sent | The change is unknown. The same message asks again with the same request | The pick is dropped and the message is not sent |
| A turn still runs | The answer is dropped | The change is unknown | The message waits and asks again with the same request |
| The chat is read again after the change | The reading is dropped and nothing is sent | The change is made but not shown. The next send reads first | The same |

## Requirements

- **CHATCORE-001**: One function says what a message needs before it goes. A message written for the model the chat is on goes as it is. One that carries the person's pick asks for the change first, unless another change is on its way. One without a pick does not go when the chat is on another model or its model is not known. Nothing goes while a change that was made still has to be read. A change whose outcome is unknown is asked for again with the same request. While a turn runs, a message that may need a change waits for it to end.
  Required scenarios: every-case-has-one-answer, same-request-again, waits-for-a-running-turn
- **CHATCORE-002**: A message goes on a new model only after the gateway confirmed that model for that request and the chat was read again. When the message or the change is replaced during either wait, nothing more is done for it.
  Required scenarios: confirmed-then-read-then-sent, other-answer-is-not-taken, let-go-while-asking, let-go-while-reading, refused-unknown-and-waiting
- **CHATCORE-003**: The core imports neither app, no screen and no store, so either app can use it alone.
  Required scenarios: imports-neither-app

- **CHATCORE-004**: A model picked in the panel is for the chat it is picked in. It opens no tab and asks the gateway for nothing. The picker shows it, a line above the message box names both models until the change is asked for, and the next message makes the change. Picking the model the chat runs on leaves nothing to change, unless a change is still unknown or a message waits. A chat the gateway never made starts on the pick.
  Required scenarios: same-chat, picked-back, not-made-yet
- **CHATCORE-005**: In the panel, a message that needs a change while the agent works waits in the chat, marked "Waiting", and so does every ordinary message after it. They go in order once the chat is at rest and has been read: the change first, then each message, and only on the model it was written for. A person can take a waiting message back into the message box until its change is asked for; the change then falls to the next one that waits. A message whose picture was kept over a restart can’t be taken back, since the message box can’t hold that picture. What waits is kept when the panel opens again. A spoken message and an answer from a card never wait: they take the pick when the chat is at rest, and go at once on the model it runs on otherwise. When another agent is picked, a picture is not held back by what the running agent takes: the gateway decides. An open permission question stays as it is.
  Required scenarios: waits-in-order, busy-after-all, taken-back, never-waits, kept-over-a-restart, picture-for-the-picked-agent, panel-picks-a-model, panel-picks-a-model-webkit
- **CHATCORE-006**: A change that is refused drops the pick, sends nothing, gives the words back and says why in the window's words. A change whose answer is lost keeps the pick, and the next message asks with the same request. When the chat cannot be read after the change, nothing is sent. The chat is followed again after every one of these.
  Required scenarios: refused, unknown, not-read-again, still-followed
- **CHATCORE-007**: A chat in the panel is followed again after every message and every control that ends, in whatever order they end. A message that was refused or never answered while another change was on its way does not leave the chat silent.
  Required scenarios: refused-while-access-changes, unanswered-while-access-changes

## Plan

- [x] `window` The window's model change runs on the core and its own copy is gone.
- [x] `panel` The panel's model change runs on the core, and a pick changes the chat it is made in.

## Evidence

- CHATCORE-001: `src/chat-core/model/model-change.test.ts`
- CHATCORE-002: `src/chat-core/application/make-model-change.test.ts`,
  `src/chat-core/adapters/ask-for-model.test.ts`
- CHATCORE-003: `scripts/architecture/chat-core-boundary.test.mjs`, run on the
  whole source tree by `scripts/check-architecture.mjs`
- CHATCORE-007: `src/conversation/adapters/store/still-followed.test.ts`
- CHATCORE-004 to 006: `src/conversation/adapters/store/pick-model.test.ts`, and the
  running panel in `verification/eval/desktop/stories/panel-picks-a-model.ts`. The
  orders are drawn in [Change the model in the panel](../../../docs/state/services/desktop/chat/change-the-model-in-the-panel.md)
