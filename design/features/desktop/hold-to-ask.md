# Hold two keys to ask

## User intent

From any app, a person holds Option and Control, says what they want to know
about what is on their screen, and lets go. Nessa gets the words and a picture
of the screen and works on it in the background. While the keys are held only a
slim bar with the words shows; nothing pops up afterwards. Every ask goes to
one lasting chat, which the panel shows when it is opened with its own keys.
Another tool may use the same two keys, so they can be changed or turned off.

Sources:

- [Issue 3298](https://github.com/nessalabs/nessa-agent/issues/3298).
- [Speak into the composer](composer-dictation.md): the same attempt, microphone
  and speech model. Its rule that speaking never sends holds for composers;
  holding the keys is the act that sends here.
- [Run the menu-bar panel as its own app](../../../docs/state/services/host/startup/menu-bar-panel-app.md):
  the app that owns the keys, the bar and the sending, so it works while
  Nessa's window is closed.

## Observations and assumptions

- macOS only. The system tells which modifier keys are down and counts key
  presses; neither says which key was typed.
- macOS asks once to let Nessa record the screen and once for the
  microphone. Nessa Panel uses Nessa's entry
  ([PERMGRANT-013](../host/permission-grant.md)).
- While VoiceOver is on, Control and Option are its own keys, so holding those
  two asks nothing then. Another choice still works.
- The keys count as held after 200 ms. A shortcut that uses both of them and a
  third key pressed later shows the bar for a moment and sends nothing.
- The picture and the words wait in the memory of the running app until the
  panel's page takes them. Quitting in those moments loses them.
- A picture of a whole screen is at most 2048 pixels on its longer side.
- Nessa and Nessa Panel are two apps, and each keeps its own
  [microphone lease](../../../docs/state/services/desktop/capture-lease.md). Holding
  the keys during a call or while dictating in Nessa's window therefore listens
  too; macOS lets both apps have the microphone, and neither takes it from the
  other.
- The checks in a browser use a made-up host, microphone and words. The keys,
  the picture and the macOS permissions are checked by hand on a Mac.

## Orderings

| What happens | While | Then |
| --- | --- | --- |
| Both keys down for 200 ms | nothing is open | A picture is taken before the bar shows, and the bar listens |
| Both keys down | the last ask still hands over its words | It starts as soon as that is done, if the keys are still held |
| Another key or modifier | the keys are held | Nothing is sent, and the picture is dropped |
| Another two keys, or Off, are chosen in Settings | the keys are held | Nothing is sent, and the picture is dropped |
| Either key let go | it listens | The last words are heard, then words and picture wait for the panel |
| Either key let go | the microphone has not opened | Nothing is sent, and a microphone that opens late is closed |
| Either key let go | speech is being made ready | The download goes on, and the bar says when it is ready |
| The microphone or the engine fails | it listens | The words so far are sent, and the bar says it stopped |
| The bar never answers | the keys were let go | After 40 seconds the keys work again |
| A new hold | the bar has just gone | The bar stays for the new hold |
| Several asks wait | one is being sent | They are sent in the order they were asked |
| The gateway refuses an ask | its tab was closed meanwhile | The tab opens again with the words and the picture in the message |
| An ask can't be sent | the message there already holds 20 files | The words are kept, and the chat says the picture was left out |
| The chat was deleted | an ask is being sent | A new chat takes its place and gets the ask |
| Its tab is closed | an ask is being sent | It opens again; the chat stays the same |
| An ask is sent | the panel is open on another chat | That chat stays on screen |
| An ask waits for the connection or its chat | the person opens the panel on another chat | That chat stays on screen |
| That chat waits for a permission | an ask is being sent | The question stays for the person to answer, and the ask waits in line; typing in the chat would turn it down, but the person may not have seen it |
| The panel's page reloads | an ask waits for the connection or its picture | It is read again and sent |
| Words come | more than 40 seconds after letting go | They are not sent, and the bar says so |

## Requirements

- **HOLDASK-001**: Holding exactly the two chosen keys for 200 ms starts one ask, and each ask ends once: sent by letting go, or dropped by any other key.
  Required scenarios: any-order-of-keys, short-press-asks-nothing, another-key-drops-it

- **HOLDASK-002**: While the keys are held only the bar shows, over any app and without taking the keyboard or clicks. It shows the words, not the picture, and leaves after the keys are let go. The panel does not open.
  Required scenarios: only-the-bar, leaves-after-letting-go

- **HOLDASK-003**: Letting go sends the words with one picture of the screen under the pointer, as it was when the hold began, without Nessa Panel's own windows. It is sent once, and what the person was writing in that chat stays as it was. With no words nothing is sent, and the bar says so.
  Required scenarios: one-chat-gets-the-words-and-the-picture, no-words-send-nothing, draft-is-left-alone

- **HOLDASK-004**: Every ask goes to the same chat, also after a restart. A new one is made only when there is none or it was deleted.
  Required scenarios: same-chat-after-a-restart, deleted-chat-is-replaced

- **HOLDASK-005**: What can't be done is said, and nothing said is lost. Without permission for the screen, or with a model that takes no pictures, the words go alone. An ask that can't be sent keeps its words and picture in that chat, and the panel opens to show it.
  Required scenarios: words-go-alone-without-permission, unsent-ask-is-kept, says-why-it-does-not-listen

- **HOLDASK-006**: Settings › Workspace › Keyboard has the choice of the two keys, or Off. A change works at once, also when Nessa Panel was started before Nessa. Settings that can't be read change nothing, and at the start they mean Off.
  Required scenarios: only-the-chosen-keys, change-works-at-once

- **HOLDASK-007**: The first hold gets the speech model, or uses the one Nessa already has, and goes on getting it after the keys are let go.
  Required scenarios: gets-the-model-first, shares-the-model

## Plan

- [x] `unit` `src-tauri/tests/ask/ask.rs` walks every state of the held keys
  with every input, and checks what waits for the panel.
- [x] `unit` `src/ask/application/ask-bar.test.ts` for the bar.
- [x] `unit` `src/panel/application/send-asks.test.ts` and
  `src/panel/adapters/ask-chat.test.ts` for the order and the one chat.
- [x] `unit` `src-tauri/tests/speech/speech.rs` for the speech model two apps share.
- [x] `eval` Story `verification/eval/desktop/stories/hold-to-ask.ts`.

## Verification

- `verification/eval/desktop/stories/hold-to-ask.ts`
- `src-tauri/tests/ask/ask.rs`
- `src-tauri/src/settings.rs`
- `src-tauri/tests/speech/speech.rs`
- `src/ask/application/ask-bar.test.ts`
- `src/panel/application/send-asks.test.ts`
- `src/panel/adapters/ask-chat.test.ts`
- `src/desktop/settings/ui/ask-keys-row.test.tsx`
