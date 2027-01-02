# Feature: Voice call lifecycle and key dialog

## User intent

From [voice-call.md](../../../docs/state/services/desktop/workspace/voice-call.md): clicking Talk with no key saved opens the key dialog without flashing a call dock; saving a key starts a listening call with its tab controls and glow, supports muting the microphone, pausing and resuming, ending the call to restore Talk, and reflects the saved key in Settings › Connections › Accounts without an input field.

During a call about a chat the person can also ask the voice itself to hang up, to open a browser tab, or to show a place in the app. The voice may only say it did so when the window did it.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| VOICECALL-001 | Talk prompts for a missing key without showing a call first, starts a listening call after saving, clears the input buffer on mute, pauses/resumes/ends cleanly, and shows the saved status in Accounts with no key input. | `spec-test: verification/eval/desktop/stories/voice-call.ts` |
| VOICECALL-002 | The gateway tells the voice about `end_call`, `open_browser_tab` and `open_place` only when the caller of `voice.startCall` says it carries them out (`windowTools: true`). A call about decisions gets `end_call` and neither of the others. | `spec-test: crates/nessa-gateway-sessions/tests/voice.rs`, `spec-test: crates/nessa-gateway-sessions/src/voice/decision.rs` |
| VOICECALL-003 | `end_call` mutes the microphone at once, lets what was asked for in the same answer finish and a held decision be sent (at most 10 seconds for both), saying it is ending, then ends the call as End does. Unmuting or pausing in that time keeps the call. It never stops the agent. | `spec-test: src/desktop/voice/application/voice-controller.test.ts`, `spec-test: verification/eval/desktop/stories/voice-acts-in-the-window.ts` |
| VOICECALL-004 | `open_browser_tab` opens a new tab in front: an address as it is, words as a search with the person's search engine, nothing as an empty tab. It is refused when the voice was talking about an agent's reply and not answering the person, and in a call about decisions. The call goes on. | `spec-test: src/desktop/voice/application/voice-controller.test.ts`, `spec-test: src/desktop/voice/adapters/window-acts.test.ts`, `spec-test: verification/eval/desktop/stories/voice-acts-in-the-window.ts` |
| VOICECALL-005 | `open_place` shows tasks, projects, the library, devices or settings, and in settings the page that fits the words in `about`. It says when no setting fits the words, and changes no setting. | `spec-test: src/desktop/voice/adapters/window-acts.test.ts`, `spec-test: src/desktop/settings/ui/settings-view.test.tsx`, `spec-test: verification/eval/desktop/stories/voice-acts-in-the-window.ts` |
| VOICECALL-006 | Words the window carried out are not sent to the agent with the person's next request. A request that asks for both reaches the agent whole. | `spec-test: src/desktop/voice/application/voice-controller.test.ts` |
| VOICECALL-007 | A Stop asked of the voice answers what happened: `stopped`, `nothing_running` only when nothing ran, `could_not_stop` when it was refused, and `unknown` when no answer came. The voice never says nothing is running after a Stop that failed. | `spec-test: src/desktop/workspace/adapters/store/chat-acts.test.ts` |

## Scenarios

- `voice-call-key-dialog-listening-mute-pause-resume-and-end` (`VOICECALL-001`): click Talk with no key saved, verify `[data-voice-key="dialog"]` opens with no `.voice-dock`, save a key, verify `.voice-dock[data-phase="listening"]`, `.voice-glow`, and tab controls appear, mute and unmute microphone verifying `input_audio_buffer.clear`, pause and resume the call, end the call to restore Talk, and verify Accounts displays `[data-setting="voice"][data-voice-key="saved"]` with zero inputs.
- `voice-opens-a-tab-shows-a-setting-and-closes-itself` (`VOICECALL-003`, `VOICECALL-004`, `VOICECALL-005`): in a listening call about a chat, ask for the theme setting and see the Appearance page, ask for a new browser tab and see Settings close and an empty tab in front, ask for a page by its address, then say "Close yourself" and see the call end, the tab over the composer go and Talk come back, with nothing sent to the agent and nothing stopped.
