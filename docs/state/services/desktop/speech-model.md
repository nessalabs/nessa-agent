---
id: desktop-speech-model
title: Download the speech model on first use
kind: statechart
status: proposed
parent: desktop
summary: The first press of the microphone downloads the speech model once; the
  microphone opens only for a chat that is still waiting, and only a checked
  file is used.
sources:
  - src/desktop/ui/composer.tsx
  - src-tauri/Info.plist
diagramLinks: {}
model:
  spec: tla/services/desktop/SpeechModelFile.tla
  config: tla/services/desktop/SpeechModelFile.cfg
modelCheck:
  checker: tlc-1.7.4
  date: 2026-12-29T19:55:57.436Z
  config: tla/services/desktop/SpeechModelFile.cfg
  modelDigest: 3188c864551198730efc8b1c20834532120c7276e406416665930d1d0e7d5939
  states: 115
  held:
    - OnlyACheckedFileIsUsed
    - OnlyTheCurrentDownloadCounts
    - DroppedNeverAsks
    - WaitingHasADownload
    - NoPartLeftBehind
    - EachDownloadHasItsOwnPart
  broke: []
  unchecked: []
---
# Download the speech model on first use

This is a proposal for [#1544](https://github.com/nessalabs/nessa-agent/issues/1544), not available behavior. Speech is recognized on the person's own device, so the app needs one model file. It is not part of the installer. The first press of the microphone fetches it, and the desktop host owns that file.

```mermaid
stateDiagram-v2
    [*] --> Missing
    Missing --> Getting: microphone pressed / this chat waits
    Getting --> Checking: all bytes arrived
    Checking --> Ready: digest matches / move into place, ask for the microphone if the chat still waits
    Checking --> Missing: digest differs / remove, tell the waiting chat
    Getting --> Missing: Cancel, or the download failed / remove the part
    Getting --> Getting: another chat opens / that chat stops waiting
    Ready --> Missing: the file cannot be read
    Ready --> Ready: microphone pressed / ask for the microphone
```

- **Waiting is not listening.** The microphone lease is not taken while the
  file arrives. [Dictation](chat/dictate-into-the-composer.md) starts when the
  file is ready.
- **Leaving stops the wait, not the download.** If the person opens another
  chat, the file still arrives, but no microphone opens by itself. Pressing
  the microphone again joins the download that is running.
- **Cancel stops both.** A result from a cancelled download is ignored.
- **Each download writes its own part file.** It is moved into place only
  after its digest matches the one in the app. Parts left by a quit are
  removed when the app opens.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `OnlyACheckedFileIsUsed` | The file in place always matched its digest. |
| `OnlyTheCurrentDownloadCounts` | A cancelled or older download changes nothing. |
| `DroppedNeverAsks` | A chat that was left or cancelled never opens the microphone. |
| `WaitingHasADownload` | A chat never waits with nothing on its way. |
| `NoPartLeftBehind` | With no download running, no part file remains. |
| `EachDownloadHasItsOwnPart` | Two downloads never write one file. |

The model covers two presses, two downloads and one quit. It has no claim about
how long a download takes. The negative controls are in
[composer-dictation.mjs](../../../../scripts/state-docs/probes/composer-dictation.mjs).
