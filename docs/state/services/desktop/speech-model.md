---
id: desktop-speech-model
title: Download the speech model on first use
kind: statechart
status: implemented
parent: desktop
summary: The first press of the microphone downloads the speech model once; the
  microphone opens only for a chat that is still waiting, and only a checked
  file is used.
sourceRevision: "bcb4c8321dd3733c3878f45f91eb4d0fcbdbde94"
sources:
  - src-tauri/src/speech/domain.rs
  - src-tauri/src/speech/application/model.rs
  - crates/nessa-https-archives/src/infrastructure/https_archives.rs
  - crates/nessa-https-archives/src/application/pinned.rs
  - src-tauri/src/speech/infrastructure/shelf.rs
  - src-tauri/src/speech/infrastructure/commands.rs
  - src-tauri/tests/speech/speech.rs
  - src/dictation/application/dictation-controller.ts
diagramLinks: {}
model:
  spec: tla/services/desktop/SpeechModelFile.tla
  config: tla/services/desktop/SpeechModelFile.cfg
modelCheck:
  sourceRevision: "9d85e5d72f2dd381a7dfa4755f6d30fba26e5db4"
  checker: tlc-1.7.4
  date: 2026-12-30T01:29:23.687Z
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

Speech is recognized on the person's own device, so the app needs a model: one file for words and one that tells speech from silence. It is not part of the installer. The first press of the microphone fetches it, and the desktop host owns both files. This page calls them the file, because they are fetched, checked and placed together.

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
  The host numbers what it tells the window, so a waiting chat does not take
  the end of an earlier download for its own.
- **Each download writes its own part file.** It is moved into place only
  after its digest matches the one in the app. Parts left by a quit are
  removed when an app opens an hour or more later.
- **Two apps share the file.** Nessa and Nessa Panel (for
  [holding two keys to ask](../../../../design/features/desktop/hold-to-ask.md))
  each run this page and use one folder. An app looks again before it
  downloads, so a file the other placed is used. If both download at once, the
  one that finishes second keeps the file that is there and removes its own
  part. They take turns to place or remove it, held by a lock on `.placing`. A part younger than an hour may be the other app's running download, so
  it is left alone. A file that is missing is fetched again; only a file that
  can't be read is removed.

## Rules the model checks

| Rule | Meaning |
|---|---|
| `OnlyACheckedFileIsUsed` | The file in place always matched its digest. |
| `OnlyTheCurrentDownloadCounts` | A cancelled or older download changes nothing. |
| `DroppedNeverAsks` | A chat that was left or cancelled never opens the microphone. |
| `WaitingHasADownload` | A chat never waits with nothing on its way. |
| `NoPartLeftBehind` | With no download running, no part file remains. |
| `EachDownloadHasItsOwnPart` | Two downloads never write one file. |

The model covers two presses, two downloads and one quit of one app. It has no
claim about how long a download takes, or about the second app; tests in
`src-tauri/tests/speech/speech.rs` cover the two apps together. The negative controls are in
[composer-dictation.mjs](../../../../scripts/state-docs/probes/composer-dictation.mjs).
