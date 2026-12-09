# Feature: Voice call lifecycle and key dialog

## User intent

From [voice-call.md](../../../docs/state/services/desktop/workspace/voice-call.md): clicking Talk with no key saved opens the key dialog without flashing a call dock; saving a key starts a listening call with its tab controls and glow, supports muting the microphone, pausing and resuming, ending the call to restore Talk, and reflects the saved key in Settings › Connections › Accounts without an input field.

## Rules

| ID | Rule | Check |
| --- | --- | --- |
| VOICECALL-001 | Talk prompts for a missing key without showing a call first, starts a listening call after saving, clears the input buffer on mute, pauses/resumes/ends cleanly, and shows the saved status in Accounts with no key input. | `spec-test: verification/eval/desktop/stories/voice-call.ts` |

## Scenarios

- `voice-call-key-dialog-listening-mute-pause-resume-and-end` (`VOICECALL-001`): click Talk with no key saved, verify `[data-voice-key="dialog"]` opens with no `.voice-dock`, save a key, verify `.voice-dock[data-phase="listening"]`, `.voice-glow`, and tab controls appear, mute and unmute microphone verifying `input_audio_buffer.clear`, pause and resume the call, end the call to restore Talk, and verify Accounts displays `[data-setting="voice"][data-voice-key="saved"]` with zero inputs.
