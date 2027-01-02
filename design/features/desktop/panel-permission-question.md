# One plain permission question in the panel

## User intent

The menu-bar panel exists to make agents easy to use. When an agent needs a yes,
the panel asks one short question in plain words, joined to the message box, with
**Not now** and **Allow**. Typing a message meanwhile answers nothing. Nobody
has to read a tool's name or its arguments, but both stay one press away.

Tracking issue: `#3269`. The
[state page](../../../docs/state/services/desktop/chat/answer-a-permission-question-in-the-panel.md)
owns the chart and the model.

## Observations and assumptions

- The gateway decides what is asked and what an answer does. This feature changes
  only how the panel shows a review and answers it.
- What a saved "always" covers is [the gateway's to say](../agents/lasting-permissions.md).
  The panel offers one only when the gateway does.
- A press that lands within half a second of a question appearing was meant for
  what was there before.
- The agent program names its own tools and says which connected app a tool belongs
  to. The panel trusts that name for its sentence, as the gateway does for its rules.
- Whether a push can replace what is there is read by the gateway, from the same
  words it reads the push from.
- The desktop window keeps its own cards. Both read the same sentences for a
  command, a page and a publish.

## Requirements

- **PANELASK-001**: The panel shows one waiting question at a time, on top of the message box, and says how many wait. A newer question never takes the place of the one being read.
  Required scenarios: every-order-of-questions, front-keeps-its-place, a-new-question-waits-its-turn
- **PANELASK-002**: A press answers only a question that was drawn for half a second in a window the person could see. "Allow all" answers exactly the questions its open list names, and stops at the first that is refused. A push Nessa recognised, a publish and a command that uses a secret are never in that list.
  Required scenarios: next-question-waits-again, late-questions-are-not-covered, press-too-soon, next-one-needs-its-own-press, hidden-does-not-count, allow-all-names-what-it-covers, allow-all-stops-at-a-failure, allowed-one-by-one, a-held-key
- **PANELASK-003**: Every kind of permission has a plain sentence. A command is always in view, a push the gateway reads as one that can replace what is there says so, and every argument the agent sent, with the tool's own name, can be read under Details.
  Required scenarios: every-kind-in-plain-words, nothing-is-left-out, unreadable-arguments
- **PANELASK-004**: Allow and Not now are for this once. A lasting choice is offered only where its label says what it covers: a page, an installed app, a connected app's tool, or [what the gateway would save](../agents/lasting-permissions.md). The agent's own lasting choice is offered for anything else only when it gives no other way to allow, in its own words.
  Required scenarios: lasting-choices, only-a-lasting-allow, the-agents-own-lasting-choice
- **PANELASK-005**: Words sent while questions wait, by typing, Retry or Send again, answer none of them: every question keeps waiting for a press, and the agent gets the message once the running answer has ended. Words sent during an "Allow all" stop it before its next question, which keeps waiting too, and go after the answer already given. Messages keep their order. Asking again after a message whose arrival is unknown answers nothing either. The window does the same.
  Required scenarios: words-stop-an-answer-on-its-way, two-messages-keep-their-order, every-way-of-sending, asked-again-after-a-lost-reply
- **PANELASK-006**: The question says when it is loading, when it could not load (with Try again), and when its last minute has begun. Its buttons rest while the gateway is away or an answer is on its way, and an answer to a question settled elsewhere raises no error.
  Required scenarios: loading-and-failed, last-minute, no-answer-offline, focus-goes-back, answered-elsewhere, settled-elsewhere
- **PANELASK-007**: A request for more access asks in the same place, in Nessa's own words, with the agent's words under Details. Full access is the only red Allow, and its warning stays in view for as long as Allow can be pressed.
  Required scenarios: access-in-the-same-place, access-refused, own-words-for-access, warned-before-allow
- **PANELASK-008**: From the real panel against a real gateway, a person allows one question and types while the next one waits. The question stays, a press answers it, and the agent then gets the words. A question answered in another window leaves without an error.
  Required scenarios: panel-asks-one-at-a-time-and-takes-words, panel-asks-one-at-a-time-and-takes-words-webkit
- **PANELASK-010**: A question nobody answered in time leaves one quiet line in the chat that says what it was; for a command, the command itself. While that is the newest turn and the person has said nothing since, nothing else waits for the person, the agent's own question to its owner included, and the gateway answers, the last such line of the turn offers Ask again. Pressing it shows no message: the line says it is asking again until the agent's next answer begins, and the button reads Try again when it didn't work. The gateway names the question; the panel never reads it out of a sentence.
  Required scenarios: the-gateway-names-what-was-skipped, says-what-was-missed, asks-again-without-a-message, when-ask-again-is-offered, asks-again-against-a-gateway, asks-again-against-a-gateway-webkit
- **PANELASK-020**: To ask again, the panel names the turn (`reviews.retry`). The gateway reads which questions of that turn ran out since the person last spoke, tells the agent in words of its own, short whatever the questions held, and starts an answer with the standing of the person who pressed, so an owner is offered the same lasting choices as in an answer to their own words. The chat shows that input as no message. However often and from wherever it is pressed, a turn is asked again once. A turn that missed nothing, and a chat that isn't the person's, are refused and nothing is sent.
  Required scenarios: the-agent-is-asked-and-the-chat-shows-no-message, pressing-twice-asks-once, only-a-missed-question-of-ones-own-chat-is-asked-again, only-what-was-missed-since-the-person-spoke-is-asked-again, the-agent-is-told-which-questions-in-bounded-words, one-turn-has-one-id
- **PANELASK-011**: The agent's own question asks in the same place, one card at a time, with the others tucked behind it and a way to move between them. It waits behind a permission question and a request for more access. A press, Enter or words count only once the card in front was drawn for half a second and while the gateway can be reached. A newer question waits its turn, and each keeps what was picked on it, in its own chat.
  Required scenarios: question-keeps-its-place, question-press-too-soon, double-press, question-offline, one-card-at-a-time, another-chat, question-loading
- **PANELASK-012**: One question with one pick is answered by the press. Anything else is sent once, whole, by Send or Enter. Enter goes on with what is picked: to the next open card, and to Send when every card is done. On an option that is not picked, Enter picks it first. Skipping a required question declines them all, and its button says so.
  Required scenarios: every-way-through-the-cards, one-press-answers, answered-once, enter-goes-on, enter-with-nothing, enter-picks-the-focused, press-then-enter, enter-on-an-option, focus-follows, skipped, skip-a-required-set, inherited-names
- **PANELASK-013**: Words typed in the message box answer the card in front when it takes them. A message with a file or a quote, or to a card that takes no words, is an ordinary message, except a letter that names one of its options. Words are never lost unless other words replace them: they stay on the card when the answer is refused, can be taken back to the box, and go back there by themselves when a pick or a skip takes their place or the question ended without them.
  Required scenarios: words-are-an-answer, words-for-a-required-question, typed-answer, refused-answer-keeps, question-gone-words-back, sent-words-stay-sent, question-answered-elsewhere, declined-words-back, answered-in-two-chats
- **PANELASK-014**: While a permission or the agent's own question waits for the person, the chat says "Waiting for your answer" and nothing in the chat or on its tab looks like work.
  Required scenarios: nothing-runs-while-it-waits
- **PANELASK-015**: From the real panel against a real gateway, a person answers three questions with presses and Enter, and the agent gets all three at once.
  Required scenarios: panel-answers-questions-on-the-message-box, panel-answers-questions-on-the-message-box-webkit
- **PANELASK-016**: A question that was answered or turned down stays in the chat, on the panel and in the window, where it was answered: what was asked, every option it offered, and what was picked or written. It is folded to the question and what was picked or written; pressing the question shows every option, under the letters it was asked with, and the agent's framing. Everyone who may read the chat sees it, as they see the person's messages; a chat that shows only what its agent posts keeps it too. However large the question and the answer were, the card fits one view: every question, every option and every pick stays, and only written words are cut short, ending in an ellipsis. A question that ended without an answer leaves nothing.
  Required scenarios: an-answered-question-stays-in-the-chat, a-declined-question-says-so-and-a-closed-one-says-nothing, every-option-with-the-picked, own-words-and-skipped, framing-once, folded-to-the-pick, card-in-the-chat, card-in-the-window, a-chat-of-posts-keeps-the-answer, the-largest-answer-still-fits-a-view, any-question-id-gets-a-decimal-notice
- **PANELASK-017**: The options of a question carry the letters A, B, C and on. A letter alone picks its option: pressed on an option, or typed in the message box and sent. A letter that is the whole label of an option means that option, and an option shows its letter only where that letter picks it. Any other words are own words. A decision an agent asks for can be put on the same card: one question, one pick or own words, with everything its options say and no Skip.
  Required scenarios: a-letter-for-each-option, only-a-letter-alone, a-label-before-a-letter, a-letter-only-where-it-picks, letter-pressed-on-the-card, letter-typed-in-the-box, letter-keeps-earlier-words, a-decision-on-the-card, a-folder-says-where, a-decision-has-no-skip
- **PANELASK-018**: A message that answered a decision can be drawn as that one card: the option it names, a note that was added, or its own words, from what the gateway kept with the message ([DSET-012](../agents/decision-settlement.md)). Words too long for a card stay a message.
  Required scenarios: one-card-for-a-decision, own-words-pick-nothing, stays-a-message, the-answer-comes-with-the-message
- **PANELASK-019**: The panel puts a decision an agent asks for on the question card. A press, or its letter, sends that option once as the answer to that decision; an option that picks a folder sends nothing there. Any other words, and a message with a file, go as an ordinary message. A choice that did not arrive says so and every option is offered again. Each chat keeps what became of its own choice. When the agent's own question waits too, it comes first. In the chat every message that answered, to a decision or to a request for access, is the one folded card of PANELASK-018 in place of the message, from the moment it is sent: until the gateway has said what it answered, the panel draws only what is sure, an option's exact words as that option and words that name none as own words, and leaves the rest a message, as it does with words that wait for another model; and a message sent after the answer, or after words that may be the answer, is not drawn as one. While it is on its way, or was not sent, the card says so below it.
  Required scenarios: a-press-answers-once, refused-choice-offered-again, replaced-decision-starts-clean, each-chat-keeps-its-choice, agent-question-first, only-what-is-sure, one-answer-for-a-decision, retry-keeps-what-it-answers, sent-again-is-the-answer, waiting-answer-stays-a-card, letter-or-own-words, card-in-place-of-the-message, unsent-card-says-so, a-file-stays-a-message, the-card-is-there-at-once
- **PANELASK-009** [model]: In every interleaving of asking, expiring, pressing, listing and sending, nothing is allowed that was not shown, an "Allow all" goes no further once the person sent words, words leave every question waiting and follow the answer already on its way, and words are never lost.
  Model rules: desktop-chat-answer-a-permission-question-in-the-panel#AllowedWasShown, desktop-chat-answer-a-permission-question-in-the-panel#NothingAllowedAfterWords, desktop-chat-answer-a-permission-question-in-the-panel#WordsAfterAnswers, desktop-chat-answer-a-permission-question-in-the-panel#WordsKept, desktop-chat-answer-a-permission-question-in-the-panel#QuestionsKeepWaiting

## Plan

- [x] `wording` Move the desktop's sentences into the conversation module.
- [x] `question` The desk, the words, the choices and the dock.
- [x] `words` Send a typed message while the question keeps waiting (`#3497`).
- [x] `access` Ask for more access in the same place.
- [x] `missed` The line for a question nobody answered, and Ask again.
- [x] `ask-again` Asked again by the gateway, with no message in the chat (`#3513`).
- [x] `question-card` The agent's own question on the message box (`#3388`).
- [x] `question-record` What was answered stays in the chat (`#3388`).
- [x] `folded` The folded card, the letters, and what a message answered (`#3499`).
- [ ] `decision-card` A decision asked and answered on that card, in the panel and in the window (`#3499`).
- [x] `eval` The panel against a local gateway in Chromium and WebKit.

What follows in its own change: lasting choices that name a command, a
folder or a site.

## Adversarial review

- Two questions in a row put Allow in the same place twice. A quick second press
  would have allowed the second unread, so every question waits half a second, and a
  held Return key does nothing.
- "Allow all" read the current list at first. A question arriving between opening
  the list and pressing it would have been allowed unseen. The list is now fixed
  when it opens.
- Sending words as an ordinary message left the questions waiting and the agent
  blocked behind them, so they were turned down first. Saurav chose on 2027-01-01 that
  they keep waiting, as in the window: words are not an answer, and only a press is.
- A question answered in another window came back as an error. It is typed as
  settled and says nothing.

- The sentence came from the tool's name and from arguments, so arguments could pass
  for another tool and drop the command from view, and a force push read like any
  push. `askedTool` now decides the tool once, and `askWords` adds every argument
  and the tool's own name itself, whichever sentence was picked. The test walks
  every key and value of every kind.
- Words sent while "Allow all" was still answering could lose to it. Answers now hold
  one turn per chat; words stop the turn and wait for it.
- Two messages sent behind one held answer took the turn at the same time, and a
  message sent with nothing waiting did not stop an "Allow all". Turns are now a
  line per chat, and every message stops the answer that holds it.
- The panel read "force" from the command's text, a second reader of a push. The
  gateway already read the same words, so it says so in `push.forced`.
- The panel wrote "in this project" on a choice the agent keeps for a session. Only
  Nessa's own project rules are reworded.

- Enter first meant "press what has focus". After a pointer press that undid the pick,
  and on a Mac a pressed button has no focus at all. A pointer press now gives focus
  back to the message box, and Enter there goes on.
- Picks and typed answers were held by the card at first, so another tab lost them.
  They belong to the question, and leave with it.
- An answer whose reply was lost could have given its words back and also reached the
  agent. Words of an answer on its way wait for its outcome first.

## Verification

- `src/conversation/model/question-deck.test.ts`: every order of presses on the real reducer, for five shapes of question.
- `src/panel/ui/owner-ask.test.tsx` and `src/conversation/ui/transcript-answer.test.tsx`
- `src/conversation/ui/ask-card.test.tsx` and `src/conversation/ui/transcript-activity.test.tsx`
- `src/conversation/model/option-letter.test.ts`, `src/conversation/model/owner-question.test.ts`, `src/conversation/model/message-answer.test.ts` and `src/conversation/ui/answered-card.test.tsx`
- `src/conversation/adapters/store/question-targets.test.ts`
- `verification/eval/desktop/stories/panel-agent-question.ts` and `verification/eval/desktop/stories/panel-agent-question-webkit.ts`
- `src/conversation/model/panel-asks.test.ts`: every order of three questions on the real reducer.
- `crates/nessa-conversation-stores/tests/conversation/ask_again.rs`, `crates/nessa-session-view/src/ask_again.rs` and `crates/nessa-projection/tests/projection.rs`
- `src/conversation/model/permission-words.test.ts` and `src/conversation/model/skipped-ask.test.ts`
- `src/conversation/ui/permission-question.test.tsx` and `src/conversation/ui/skipped-question.test.tsx`
- `src/conversation/adapters/store/words-and-questions.test.ts`
- `src/conversation/adapters/gateway/effects.test.ts`
- `src/panel/ui/access-ask.test.tsx`
- `verification/eval/desktop/stories/panel-ask-again.ts`, `verification/eval/desktop/stories/panel-ask-again-webkit.ts`, `verification/eval/desktop/stories/panel-permission-question.ts` and `verification/eval/desktop/stories/panel-permission-question-webkit.ts`
- The TLC run of the state page's model and its probes.
