# Answer a question on the window's message box

## User intent

When an agent in a chat asks for a decision, or asks its own questions, the
person answers right there: the question and its options sit on the message box,
lettered A, B, C. A press answers, and so does the letter and Enter, or the
person's own words. Details opens the same question in the Decisions view, which
still lists everything that waits.

Saurav, 2027-01-01: "also have A B C D as the option that users can select", "in
our regular chat window", and "i do want it to go to decisions view as well btw".
Mock: claude.ai/artifact/3krMdXzqtvuNYpaNsPeoAd. Part of `#3499`.

## Observations and assumptions

- The gateway decides what waits and takes an answer only for the exact ask.
- The Decisions viewer's reducer (`decisions-viewer.ts`) already owns what was
  picked, what is on its way and what failed, for the whole window. The card reads
  and writes that state and has none of its own besides the question in front.
- What a press, words, Skip and Enter do is the panel's `deckAfter`
  ([PANELASK-012](panel-permission-question.md)), so both chats behave alike.

## Out of scope, decided

- A decision answered on the card leaves at once. The hold with Undo stays in the
  Decisions view.
- A decision has no Skip: it is answered, or it waits.
- While the decision helper still screens an ask, and in a chat with no message
  box, the chat keeps its small line above the foot. A request for more access
  keeps its own card.

## Requirements

- **WINASK-001**: A waiting decision, or an agent's own question, asks on the message box of its chat, one at a time, with its options lettered. It is not drawn a second time in the chat.
  Required scenarios: on-the-message-box
- **WINASK-002**: A press picks, and so does a letter with Enter. One question with one pick is answered by it, once; several are sent together when each was answered. A press counts only after the card was drawn for half a second.
  Required scenarios: one-press-answers, letter-and-enter, answered-whole, goes-on-after-a-break, focus-goes-on, changed-before-sending, skipped, every-order
- **WINASK-003**: Other words typed in the box answer in the person's own words when the question takes them. With a file or a quote, or when the question takes none, they are an ordinary message. What was sent before a question came, or for another one, never answers it: it stays in the box. Words are never lost: too soon, before the card is there, or while an answer is on its way, they stay in the box, and they come back to it when a pick replaces them or the question ends without them.
  Required scenarios: own-words, too-soon-keeps-words, words-beside-picks, ordinary-message, sent-before-it-was-asked, words-survive-a-skip, words-back, words-come-back, words-come-back-once, one-answer-on-its-way
- **WINASK-004**: Details opens the question in the Decisions view. What was picked in one place shows in the other, except a half-written Rethink.
  Required scenarios: details-opens-decisions, picked-in-decisions, words-stay-beside-picks, half-written-rethink
- **WINASK-005**: From the real window against a real gateway, a letter and Enter answer a decision, the agent gets that option once, and the chat shows it as the folded card.
  Required scenarios: window-answers-on-the-message-box, window-answers-on-the-message-box-webkit
- **WINASK-006**: An option that stands for a folder opens the folder window first and sends nothing until a folder was chosen.
  Required scenarios: folder-first
- **WINASK-007**: A message that answered a decision is that one folded card in the chat, in place of the message, from the moment it is sent ([PANELASK-018](panel-permission-question.md)). A message sent after the answer, or after words that may be the answer, is not drawn as one. When it was not sent, the card says so below it; once that is dismissed the question can be answered again, or says on the message box why it cannot. A message with a file, a quote or words the person wrote in another chat, and one an agent, a plugin or an app wrote, stays a message.
  Required scenarios: one-card-for-the-answer, one-answer-for-a-decision, unsent-answer-says-so, stays-a-message, answer-comes-with-the-message

## Plan

- [x] The pure model `src/desktop/workspace/model/chat-ask.ts`.
- [x] The card, `src/desktop/workspace/ui/panes/chat-ask.tsx`.
- [x] Stories in Chromium and WebKit.
- [x] The chosen option as one card in place of the sent message, on the shared
  part of `#3499` (`src/desktop/workspace/model/sent-answer.ts`).

## Verification

- `pnpm vitest run src/desktop/workspace/model/chat-ask.test.ts src/desktop/workspace/ui/panes/chat-ask.test.tsx src/desktop/workspace/ui/panes/use-chat-ask.test.tsx src/desktop/workspace/model/sent-answer.test.ts src/desktop/workspace/adapters/gateway/earlier-turns.test.ts`
- `pnpm eval --only WINASK-005`, `pnpm eval --only DPILL-006`
