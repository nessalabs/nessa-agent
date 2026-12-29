# One plain permission question in the panel

## User intent

The menu-bar panel exists to make agents easy to use. When an agent needs a yes,
the panel asks one short question in plain words, joined to the message box, with
**Not now** and **Allow**. A person can also type what they want instead. Nobody
has to read a tool's name or its JSON, but both stay one press away.

Tracking issue: `#3269`. The
[state page](../../../docs/state/services/desktop/chat/answer-a-permission-question-in-the-panel.md)
owns the chart and the model.

## Observations and assumptions

- The gateway decides what is asked and what an answer does. This feature changes
  only how the panel shows a review and answers it.
- A saved "always" for an ordinary tool covers that whole tool in the project. Until
  a rule can name a command or a folder, the panel does not offer one for commands
  and files.
- A press that lands within half a second of a question appearing was meant for
  what was there before.
- The desktop window keeps its own cards. Both read the same sentences for a
  command, a page and a publish.

## Requirements

- **PANELASK-001**: The panel shows one waiting question at a time, on top of the message box, and says how many wait. A newer question never takes the place of the one being read.
  Required scenarios: every-order-of-questions, front-keeps-its-place, a-new-question-waits-its-turn
- **PANELASK-002**: A press answers only a question that was drawn for half a second in a window the person could see. "Allow all" answers exactly the questions its open list names, and stops at the first that is refused.
  Required scenarios: next-question-waits-again, late-questions-are-not-covered, press-too-soon, next-one-needs-its-own-press, hidden-does-not-count, allow-all-names-what-it-covers, allow-all-stops-at-a-failure
- **PANELASK-003**: Every kind of permission has a plain sentence. A command is always in view, and every argument the agent sent can be read under Details.
  Required scenarios: every-kind-in-plain-words, nothing-is-left-out, unreadable-arguments
- **PANELASK-004**: Allow and Not now are for this once. A lasting choice is offered only where its label says what it covers, and never for a push, a publish, a secret, a command or a file.
  Required scenarios: lasting-choices, only-a-lasting-allow
- **PANELASK-005**: Words sent while questions wait turn every one of them down first, and reach the agent after. A question that was already settled does not hold them back. If one cannot be turned down, the words go back to the message box.
  Required scenarios: words-turn-down, words-after-the-answers, already-answered, words-come-back
- **PANELASK-006**: The question says when it is loading, when it could not load (with Try again), and when its last minute has begun. Its buttons rest while the gateway is away or an answer is on its way, and an answer to a question settled elsewhere raises no error.
  Required scenarios: loading-and-failed, last-minute, no-answer-offline, focus-goes-back, answered-elsewhere, settled-elsewhere
- **PANELASK-007**: A request for more access asks in the same place, in Nessa's own words, with the agent's words under Details. Full access is the only red Allow.
  Required scenarios: access-in-the-same-place, access-refused, own-words-for-access
- **PANELASK-008**: From the real panel against a real gateway, a person allows one question and answers the next by typing. The agent gets the words after that question was turned down, and a question answered in another window leaves without an error.
  Required scenarios: panel-asks-one-at-a-time-and-takes-words, panel-asks-one-at-a-time-and-takes-words-webkit
- **PANELASK-009** [model]: In every interleaving of asking, expiring, pressing, listing and sending, nothing is allowed that was not shown, words follow the answers they imply, and words are never lost.
  Model rules: desktop-chat-answer-a-permission-question-in-the-panel#AllowedWasShown, desktop-chat-answer-a-permission-question-in-the-panel#WordsAfterAnswers, desktop-chat-answer-a-permission-question-in-the-panel#WordsKept

## Plan

- [x] `wording` Move the desktop's sentences into the conversation module.
- [x] `question` The desk, the words, the choices and the dock.
- [x] `words` Turn questions down before a typed message is sent.
- [x] `access` Ask for more access in the same place.
- [x] `eval` The panel against a local gateway in Chromium and WebKit.

What follows in its own change: harmless actions that do not ask, "Ask again" for
a question nobody answered in time, and lasting choices that name a command, a
folder or a site.

## Adversarial review

- Two questions in a row put Allow in the same place twice. A quick second press
  would have allowed the second unread, so every question waits half a second, and a
  held Return key does nothing.
- "Allow all" read the current list at first. A question arriving between opening
  the list and pressing it would have been allowed unseen. The list is now fixed
  when it opens.
- Sending words as an ordinary message left the questions waiting and the agent
  blocked behind them. They are turned down first, in the same command.
- A question answered in another window came back as an error. It is typed as
  settled and says nothing.

## Verification

- `src/conversation/model/panel-asks.test.ts`: every order of three questions on the real reducer.
- `src/conversation/model/permission-words.test.ts`
- `src/conversation/ui/permission-question.test.tsx`
- `src/conversation/adapters/store/turn-down.test.ts`
- `src/conversation/adapters/gateway/effects.test.ts`
- `src/panel/ui/access-ask.test.tsx`
- `verification/eval/desktop/stories/panel-permission-question.ts` and `verification/eval/desktop/stories/panel-permission-question-webkit.ts`
- The TLC run of the state page's model and its probes.
