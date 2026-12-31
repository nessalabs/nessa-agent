# Speak into the composer

## User intent

A person can say a message instead of typing it. They press the microphone in
the composer, speak, and press Done; the words stand in the message at the
cursor, where they can still be edited before Send. They can open another chat
or another app while they speak and nothing is lost. Cancel leaves the message
as it was. Everything is recognized on the person's own computer.

Sources, each quoted where a rule below rests on it:

- [Dictate into the desktop composer](../../../docs/state/services/desktop/chat/dictate-into-the-composer.md):
  the states of one attempt and the rules its model checks.
- [Get the speech model](../../../docs/state/services/desktop/speech-model.md):
  the download on first use.
- [Desktop capture lease](../../../docs/state/services/desktop/capture-lease.md):
  one owner of the microphone, shared with voice calls.
- [Issue 1544](https://github.com/nessalabs/nessa-agent/issues/1544).

## Observations and assumptions

- Recognition runs in the desktop app with a model that is downloaded once from
  a pinned address and checked against a pinned digest. No sound leaves the
  computer and none is kept.
- One window has at most one attempt. The workspace holds which draft is being
  spoken into; the attempt's own state lives in the dictation controller.
- The microphone is there only where the desktop app can recognize speech. A
  browser window has none.
- The model hears English.
- A person who said nothing new for two minutes has stopped speaking.
- The checks in a browser use a made-up microphone and made-up words. A real
  microphone and the macOS permission are checked by hand.

## Requirements

- **DICTATE-001**: The words land in the message at the cursor after Done, with the cursor behind them, or at its end when the message changed meanwhile. Cancel changes nothing, and undo brings the cancelled words back until the message changes. A failure keeps the words heard so far; when the chat itself is removed they go with it and the person is told. Words that go on a sentence start with a small letter, except “I”, days, months that are not also ordinary words (March and May are), and words with two capitals; other names are not known to be names. Speaking in a composer never sends, and a message is not sent while it is spoken into.
  Required scenarios: words-land-at-the-cursor, at-the-end-after-a-change, undo-after-cancel, not-sent-while-speaking, words-kept-on-failure, last-words-before-done

- **DICTATE-002**: Listening goes on when another chat or another app comes to the front, and the words go to the chat they were spoken to. The chat's row shows that it listens, the microphone in any other chat leads back to it, and the floating pill offers Done and Cancel in other apps.
  Required scenarios: keeps-listening-in-another-chat-and-app, follows-its-draft

- **DICTATE-003**: The first press gets the speech model and then listens. A chat that left the screen before listening began does not start it later, and a download or a microphone that fails says why.
  Required scenarios: first-press-gets-the-model, late-grant-is-closed, says-why

- **DICTATE-004**: One microphone is open at a time, only while an attempt listens, and it is closed on Done, Cancel, a failure, two minutes without a new word, and when the draft is gone. A microphone that cannot be confirmed closed is told to the person.
  Required scenarios: any-order, two-silent-minutes, unconfirmed-close-is-told

- **DICTATE-005**: The small boxes that open over text or beside it, where a person writes to an agent or to another person, have the microphone too, by the same rules, once the speech model is on this computer; before that they show none. Closing a small box, or sending from it, cancels what is being said into it. The reply in the Agents overview is the exception: its text is the chat's draft, so the speaking goes on after the reply closes. Escape cancels the speaking first and leaves the box next, also inside a window that Escape closes. The menu-bar panel's field for a reply to selected words is such a box; closing the panel ends the speaking and keeps the words, and holding the keys to ask takes the listening over from it: the panel lets go of the microphone and still gets its last words.
  Required scenarios: only-with-the-model, words-land-in-the-box, escape-cancels-first, closing-cancels, speaks-into-a-quote, speaks-into-a-panel-reply, closed-panel-stops-listening, other-window-takes-over

## Plan

- [x] `model` TLA+ models `docs/state/tla/services/desktop/chat/ComposerDictation.tla`
  and `docs/state/tla/services/desktop/SpeechModelFile.tla`.
- [x] `eval` Stories `verification/eval/desktop/stories/dictate-into-the-draft.ts`,
  `dictate-elsewhere.ts`, `dictate-first-use.ts` and `dictate-into-a-quote.ts` in the Chromium window with
  the fake host.
- [x] `unit` `src/dictation/application/dictation-controller.test.ts`
  drives the controller through random orders of presses, answers and failures.
- [x] `unit` `src/desktop/workspace/application/usecases/composer-speech.test.ts`
  for where the words land, undo and Send.
- [x] `unit` `src-tauri/tests/speech/speech.rs` for the download and the attempt in
  the desktop host.

## Verification

- `verification/eval/desktop/stories/dictate-into-the-draft.ts`
- `verification/eval/desktop/stories/dictate-elsewhere.ts`
- `verification/eval/desktop/stories/dictate-first-use.ts`
- `verification/eval/desktop/stories/dictate-into-a-quote.ts`
- `src/dictation/application/dictation-controller.test.ts`
- `src/desktop/workspace/application/usecases/composer-speech.test.ts`
- `src/dictation/adapters/microphone.test.ts`
- `src/dictation/adapters/sound-worklet.test.ts`
- `src/dictation/application/spoken-boxes.test.ts`
- `src/desktop/dictation/ui/spoken-field.test.tsx`
- `src/conversation/ui/quote-selection.test.tsx`
- `src/composition/panel-dictation.test.ts`
- `verification/eval/desktop/stories/panel-chat-quotes.ts`
- `src/desktop/ui/composer-dictation.test.tsx`
- `src-tauri/tests/speech/speech.rs`
