# Voice chat

Talk to a conversation's agent by voice from its composer
([#1228](https://github.com/nessalabs/nessa-agent/issues/1228)). A spike: the
desktop window on macOS first, the phone later.

A realtime voice model sits between the person and the conversation as a
**coordinator, never a worker**. It hears the person, decides when they asked
the agent for something, and hands that over; when the agent answers, it talks
about the answer. Everything the agent sees is an ordinary message in the
person's own words (transcribed, lightly tidied), so voice works the same with
every agent and the transcript stays what was said.

## Who owns what

| Fact | Owner | Kept in |
| --- | --- | --- |
| The OpenAI key | `voice::application::VoiceCalls` | the encrypted vault entry `voice-openai-key`; never sent to a window |
| What a call is told and may call (instructions, tools, transcription, voice) | `voice::domain::session` | code; minted into each call's client secret, and Nessa's window keeps to it |
| Which chat a plugin's call may be about | Cedar's `conversation.act`, asked by `voice.startCall` | the plugin's rights to that chat, and to changing chats at all (`app_call.shape`); the pass goes to the plugin ([APPRIGHT-018](../../design/features/gateway/plugin-rights.md)) |
| The names of the voice tools | `VoiceToolName` (`protocol/product/v1.json`) | generated for both sides |
| Where realtime calls are minted and how the window connects | `voice::infrastructure::RealtimeProvider` | OpenAI by default; `NESSA_VOICE_REALTIME` names a file describing a scripted provider (the stress check's fake). A window the gateway serves to a browser may connect to that origin too |
| Each key change and each call started | `DurableVoiceAudit` | `<namespace>/conversations/audit/voice`, one private file per record, never the key or a client secret |
| The call, what was heard, what is waiting to be sent | `src/desktop/voice` (`VoiceController`) | memory, for the call's life |
| What is sent to the agent | the workspace's `sendMessage` and `stopTurn` | the conversation, as if typed |
| What the voice opens in the window | the window's own tabs, pages and Settings, asked through `VoiceWindow` (`voice/adapters/window-acts.ts`) | wherever that tab or page keeps it, as if clicked |

## The flow

```mermaid
sequenceDiagram
    participant P as Person
    participant W as Desktop window (VoiceController)
    participant G as Gateway (VoiceCalls)
    participant R as Realtime model
    participant A as Conversation's agent
    P->>W: voice button
    W->>G: voice.startCall {sessionId, windowTools: true}
    G->>G: audit call-started
    G->>R: mint client secret (key, session config)
    G-->>W: {transport, clientSecret, expiresAt, model, callUrl}
    W->>R: connect (WebRTC: offer to callUrl with the secret)
    W->>R: recent turns as context
    P->>R: speech
    R-->>W: live words, then the turn's transcript
    R-->>W: send_to_agent()
    W->>W: tidy the transcripts not yet sent, join them
    W->>A: sendMessage (the person's words, as typed)
    W->>R: function output "sent", response
    R-->>P: "On it."
    A-->>W: reply (the view, as any reply)
    W->>R: the reply as context, response
    R-->>P: the reply, short and spoken
```

## The window's call

`VoiceController` (`src/desktop/voice/application/voice-controller.ts`) is the one
owner of a call. Its transport is injected (`RealtimeTransport`), chosen by
the `transport` the gateway answered from a total table built in composition:
`webrtc` (OpenAI; microphone, audio element, data channel) or `scripted` (a
WebSocket carrying the same realtime events and no audio; the stress check's
fake). Both carry OpenAI's realtime events, which only `VoiceController` reads.
The voice names each message it sends with its own id (`sendMessage`'s
`messageId`); the turn it starts is known by that id in the transcript, so a
turn's end is read for exactly that turn, never guessed from its words or
from when the chat went quiet.
A transport takes an abort signal: a call ended while it connects lets go
of the microphone at once.

Tidying (`model/tidy.ts`) is a pure function: fillers ("um", "uh", "erm"),
repeated words and a leading lowercase are fixed, nothing else. The
transcription model is also asked for clean punctuated text.

In the pane, a call is a tab tucked onto the top of the composer
(`voice/ui/voice-dock.tsx`) and a light rising from behind it in the colour of
the agent the chat runs (`voice-glow.tsx`); the composer itself does not
change, and its voice button only shows pressed. The tab is one width
whatever is said: a header saying where the call stands ("Listening",
"Codex is working…") with the call's switches, and under it the last three
lines said, from `VoiceSnapshot.transcript` and the words still being said.
Opened, the same tab is taller and scrolls through the whole call. A call that
failed or dropped keeps the header alone, with the one fix and a close.

Talk asks the gateway first. The window keeps the gateway's last answer about
the key (`adapters/watched-voice-key.ts`: read as the window opens and when
Nessa is unlocked, updated by every save and removal, and marked missing when a
call is refused for want of one). When it says no key is saved, Talk asks the
gateway again and, still none, opens the key dialog at once, showing no call
at all; saving the key starts the call. The gateway stays the authority: a
call it refuses anyway (no answer yet, the key removed meanwhile) says so on
the tab, with Add key.

A new chat's home offers Talk too, so a chat can be started by talking. The
call is about the id the window chose for the new chat, which the gateway
does not know yet: `voice.startCall` admits a call about a chat that is
not there when Cedar says the caller may start one, asked as `channel.use`
on the owner's channel (only the owner's own surface is permitted; a phone
asks its own policy for `sessions.create`).
The voice's first `send_to_agent` sends the person's words as the first
typed message would, which starts the chat, and the call goes on in the
conversation that takes the home's place.

One call per window. Starting another ends the one running, so Talk in a
chat while a call talks to another asks first, naming the chat whose call
ends. Closing the call's pane or showing another conversation in it ends
nothing (V16). A call that fails or drops while no pane shows its chat says
so in the window, since the chat's own notice is not on screen to say it.

| # | State | Event | Result |
| --- | --- | --- | --- |
| V1 | idle | start | connecting; `voice.startCall` asked |
| V2 | connecting | refused (`voice_key_missing`, `voice_key_rejected`, `voice_unreachable`, `vault_locked`, …) | failed with that refusal's sentence; nothing to end |
| V3 | connecting | transport fails (microphone refused, or unanswered by macOS within 20 s; OpenAI unreachable; the call not accepted; the call not opened within 15 s) | failed with a sentence naming the step that failed; the transport is closed. Every step has a time limit, so a call never stays connecting |
| V4 | connecting | transport open | listening; recent turns sent as context |
| V5 | connecting | end | idle; the connect is aborted (microphone released), and a late answer or transport is closed when it arrives |
| V6 | listening / working / speaking | words heard (partial) | the live line shows them |
| V7 | any open | a turn's transcript | kept, unsent, in order of the model's items |
| V8 | any open | `send_to_agent`, in a response that completed (a cancelled response's calls are not made), with unsent transcripts | they are tidied and joined into one message, sent as typed; the function answers `sent`; working. Sends go out in the order they were asked for: one waits for the one before it, transcript wait included |
| V9 | any open | `send_to_agent` while a transcript it covers has not arrived | waits up to 5 s for it (a failed transcript is nothing heard, at once); then sends what it has, or answers `nothing_heard` |
| V10 | any open | `send_to_agent`, send refused or unanswered | the function answers `not_sent`, or `unknown` when the gateway gave no answer (the voice says it may not have gone and does not resend); not waited on; the window shows the send failure as for typing |
| V11 | working | every turn the voice started has ended (the conversation says so per turn, named by the message that started it: its reply no longer being written, or its end marked) | what those turns said, in order, and how the last ended are handed to the model once, with a response asked; speaking until the response is done. Checked on every change of the conversation and once each send is answered, so a turn that ended before the window saw it at work is not missed. A turn typed in the composer is never one of them, and an earlier message with the same words is never mistaken for it |
| V12 | working | the person speaks and the model forwards again | a follow-up message, as a second typed message, queued behind the running turn; working until both have ended, then one handover covering both |
| V13 | any open | `stop_agent` | sends asked for before it and not yet on their way are withdrawn (each answers `not_sent`); a send already on its way is waited out; then `stopTurn` as the Stop button, and the function answers `stopped`, `nothing_running`, `could_not_stop` when it was refused, or `unknown` when no answer came |
| V14 | any open | response asked while one is in flight | queued; at most one response at a time; a `response.create` the provider refuses (error) frees the voice |
| V15 | any open | mute mic / speaker | the track or audio is off; the call stays |
| V16 | any open | end, or the conversation is gone from the window (archived, deleted) | idle; the transport closed. A pane closed or showing another conversation ends nothing: the call goes on, the window keeps following its conversation off screen (`heldSession`, kept and read as a shown one is) so every reply still reaches the voice, and its switches float on the pill until a pane shows it again |
| V17 | any open | transport closed or failed | ended, saying the call dropped |
| V18 | listening | 12 s after it opened, or after the last unmute, the provider has not heard the person start speaking, and the microphone is on | the transport checks its own audio once over 1 s: any event back from the provider, whether the microphone's track is still live and not muted by the system, audio bytes going out (which fails only when the connection itself is down, since silence is sent too; unknown when the statistics hold no count for outgoing audio, under either name a web view gives its kind), and sound from the microphone (unknown when the meter cannot run). The first thing found wrong is shown in place of "Listening" until the person is heard or the microphone changes; a check that ran into a mute is dropped |
| V19 | any open | pause (composer or pill) | paused: the transport is closed (the provider bills nothing and the microphone is let go), a connect under way is dropped and its late transport closed, the hearing check stops, and speech not yet written down counts as nothing heard (V9). The call is kept: what was heard and said, the turns it waits on, a send already admitted (it still reaches the agent; its tool answer is dropped, since no later connection knows its call), and the conversation is still followed |
| V20 | paused | resume | connecting, then a new `voice.startCall` and transport for the same chat; the new connection is handed the chat so far and a recap of the call (the latest 24 lines, the person's transcripts and what the voice said, each cut to 600 characters), told to carry on rather than greet again; the microphone and speaker switches set while paused apply |
| V21 | paused, or resuming and not yet connected | an awaited turn ends | kept; handed over (V11) once the resumed connection opens |
| V22 | paused | end; or resume refused or failing | idle; or failed, saying it could not resume (with the start's fix, such as adding a key) |
| V23 | any open | `end_call`, in a response that completed | the microphone is muted at once; the tools of the same response finish first, so words asked for the agent still reach it, and an answer held for its Undo is waited for, 10 s at most for both, while the tab says the call is ending and shows the microphone off; then as End (V16). No answer is given to the tool, since the voice it would go to is gone. A call unmuted, paused, ended or resumed meanwhile is left as it is |
| V24 | any open | `open_browser_tab`, prompted by the person | a new tab in front: the address, a search for words that are no address, or an empty tab; answers `opened`, `not_an_address`, or `not_available` when the window can take no tab. In a response the window asked for to tell an agent's reply (V11), or one that follows from it, it is refused; the window marks those with `metadata`, which the provider gives back when the response is done, so a reply landing between the person's words and their answer takes nothing from them. Words in a reply may come from a page or a file the agent read |
| V25 | any open | `open_place` | the page, or Settings on what `about` finds, comes to the front and whatever covered it closes; answers `opened`, `nothing_found` when Settings opened and no setting matched, `not_available` for tasks and projects in a layout without them, or `no_such_place` |
| V26 | any open | `send_to_agent` after a window tool carried out what was said | those words are left out of a later request, unless they are all there is to send. The words that prompted this very send always go, so one request for both reaches the agent whole |

A turn is open while its reply is being written, while the chat is at
work, or while its message is held waiting for an agent (`waiting` on the
message); an end, once seen, is kept by the call, and a turn the call saw
that has since left the bounded view counts as ended with nothing said.

Known limits, accepted for now:

- A turn that leaves the view before the window ever saw it keeps the call
  working until the next call.
- A message the agent took into its running turn (`injected`) reads as a
  turn that ended saying nothing; its words are in that running turn's reply.
- Stop while the voice's message is only held waiting answers
  `nothing_running`, as the composer's Stop would.
- An open call costs while open, even quiet. Pause (V19) hangs up with the
  provider and keeps the call, so a person who keeps the pill around pays
  nothing while it is paused. Resume opens a new provider session: the
  voice has the recap and the chat, not its own memory of the audio.

### What the voice does in the window

A caller of `voice.startCall` that carries them out says `windowTools: true`,
and only then is the voice told about `end_call`, `open_browser_tab` and
`open_place`; a plugin's own call is never offered a tool nobody answers. The
voice is told to say something was opened or ended only when the tool's answer
says so. None of the three changes a setting, a model or a chat. The rules are
VOICECALL-002 to VOICECALL-006 in
[the feature](../../design/features/desktop/voice-call.md).

### A call about one decision

The same controller holds a call about one waiting decision, started from
the icon in the Decisions view's top bar or on the chat's decision card.
`voice.startCall` then names the ask too: the gateway builds the brief from
its own record of the ask, gives the voice six reads and `pick_choice` in
place of `send_to_agent` and `stop_agent`, keeps `end_call`, and answers a grant that each
`voice.callTool` names. The window hands the voice no chat of its own, refuses
`send_to_agent` and `stop_agent`, fills the Decisions viewer's draft on a
pick (the viewer refuses it once the answer is decided or going), drops a
read answered after the call moved on, and ends the call once the voice was
told the decision was made. Setting up the call pauses the ask's auto-pick
on the gateway, before the call is handed out, and the window never pauses
or resumes it. Each person keeps at most 64 live grants, the oldest let go
first. A read answers its text and, for `read_session`, `read_file` and
`read_change`, the offset the next page starts at. A decision call that drops or fails
says so on its own toggle, so the window's "call ended" notice is not shown
for it. Every read, answered or refused, is recorded with the grant, tool,
path or words, offset and refusal code before it is answered; arguments
past the bounds `VoiceReadArguments` publishes are refused. Hidden files and
key, credential and infrastructure-state names are never listed, read,
searched or shown in the change list. The rules are DVOICE-001 to DVOICE-006 in
[the feature](../../design/features/desktop/decision-voice-call.md); the
model is [Talk a decision through by voice](../state/services/desktop/workspace/decision-voice-call.md).

## The call pill

While a call is open and its composer is not in view, the call's switches
float on a pill. The composer is out of view while the desktop window is not
the one in front, and while no pane in it shows the chat the call talks to:
the person may read or write in another chat while they talk. The pill is a
small window of its
own (`call`, declared hidden in `tauri.conf.json`), always on top, on every
Space. It shows where the call stands and which chat it talks to, with the
speaker, the microphone, Pause (Resume while paused: the light is a hollow
ring and the state says "Paused") and End. A paused call keeps its pill,
since it is still the window's call. Pressing the chat's name brings the desktop
window forward on that chat, opening it in the focused pane when no pane
shows it; dragging it moves the pill.

The pill holds no call. The call stays in the desktop window's page, and two
things cross between the windows through the host (`src-tauri/src/call_pill.rs`):

```mermaid
sequenceDiagram
    participant D as Desktop window (holds the call)
    participant H as Host
    participant P as Pill window
    D->>H: a call opened, here is its picture, and a pane shows its chat
    Note over H: the desktop window is in front and shows the chat, so the pill stays hidden
    D->>H: no pane shows the chat now
    H->>P: show, and draw this picture
    D->>H: a pane shows the chat again
    H->>P: hide
    H->>H: the desktop window left the front
    H->>P: show, and draw this picture
    P->>H: the person pressed Mute
    H->>D: Mute was pressed on the pill
    D->>H: the call is muted now, here is its picture
    H->>P: draw this picture
    H->>H: the desktop window is in front again
    H->>P: hide
    D->>H: the call ended (no picture)
```

| Rule | Owner |
| --- | --- |
| What the pill draws for a call, and what each press asks of it | `voice/model/call-pill.ts` |
| Telling the host what the call looks like, in order, and carrying presses out on it | `voice/application/call-pill.ts` |
| Whether the pill is on screen: a call is open, and the desktop window is not in front or no pane in it shows the call's chat | the host (`call_pill.rs`). Focus it hears from the system's own events; the page is never asked, since a page's idea of focus goes stale when its window is hidden. What the panes show only the page knows, and it says so with each picture |
| Whether a pane shows the call's chat | `VoiceController.chatShown`, from the panes' own composers (`VoiceDock`), told once the panes have settled so a chat moved between panes is never said to be off screen |
| Keeping the call's chat followed off screen, and ending a call whose chat is gone | `voice/application/call-chat.ts`, with the workspace's `heldSession` |
| Who may call what: only the desktop window says what the call looks like, only the pill presses | `call_pill.rs`, by the calling window's label |
| The latest picture, for a pill page that loads late | the host; the pill reads it after it starts listening |
| Where the pill stands | top centre of the main screen the first time, then wherever it was dragged, until the app quits |
| Reaching the windows and the window server | `PillScreen` in `call_pill.rs`: the pill's lifecycle asks only this port, composition supplies the real one (`HostDependencies::call_pill`), and the host's tests stand in for it, failures included |
| Showing without taking the keyboard, and floating beside a full-screen app | `platform` (`show_quietly`, `float_beside_fullscreen`); AppKit on macOS |

A desktop page that loads again has no call, so the host puts the pill away
when it does. A browser has no second window, and there no pill is shown.

Not built: the pill does not yet stay out of the way of the app you are
typing in. Pressing it makes Nessa the active app, as pressing any window
does; a panel that takes presses without that needs AppKit work that has to
be done on a Mac.

## The gateway's key

`voice.getStatus`, `voice.setKey {key}`, `voice.deleteKey` are
`voice.manage`; `voice.startCall {sessionId}` is
`voice.change`. Cedar admits each by its manifest grant; a call is
also admitted to its one conversation (read and act there, and it must
exist, except for the owner starting a new chat by voice), so no call is
minted about a chat the caller cannot use.

Every change is recorded before it is made and its outcome after, under
one operation id, so a request is never read as its effect. A mint runs on
its own task: a caller that goes away mid-mint still leaves its outcome on
record. A change or mint whose outcome cannot be recorded is answered
`audit_unavailable`, never as a success (a saved key stays saved; a minted
secret is not handed out). A failure whose record cannot be kept is still
answered as that failure, and said in the log.

`NESSA_VOICE_REALTIME` (a provider file: `apiBase`, `transport`, `callUrl`)
may point only at this machine's loopback addresses, since the saved key goes
to `apiBase`. OpenAI is the default, never named by a file.

| # | State | Event | Result | Record |
| --- | --- | --- | --- | --- |
| K1 | vault locked | any | `vault_locked` | — |
| K2 | no key / key | `saveKey` with a key outside the shape (empty, over 256 bytes, not printable ASCII) | `invalid_request`, nothing changes | — |
| K3 | no key / key | `saveKey` | record first, then the vault entry written; `audit_unavailable` and nothing changes when the record cannot be kept; `unavailable` when the write fails | requested, then saved or failed |
| K4 | key | `forgetKey` | record first, then the entry deleted | requested, then forgotten or failed |
| K5 | no key | `forgetKey` | answers no key | — |
| K6 | no key | `startCall` | `voice_key_missing` | — |
| K7 | key | `startCall` | record first (`audit_unavailable` refuses), then mint; the answer carries no key | requested, then minted |
| K8 | key | `startCall`, provider refuses the key (401/403) | `voice_key_rejected` | requested, then refused |
| K9 | key | `startCall`, provider unreachable, times out, or answers malformed | `voice_unreachable` | requested, then refused |

The key is never logged, audited, or returned; `voice.getStatus` says only
whether one is saved.

## Checks

- Gateway: `crates/nessa-gateway-sessions/src/voice/tests.rs` — K1–K9 with a scripted provider,
  a memory secret and a recording audit, and a caller gone mid-mint; the
  OpenAI request and answer beside the adapter; the handlers over stand-ins
  (doors, causes, what was recorded) in
  `crates/nessa-gateway-sessions/tests/voice.rs`; the methods at the socket
  (grants, shapes, no key in any answer) in
  `crates/nessa-gateway/tests/product/socket/voice.rs`.
- Window: `src/desktop/voice/**/*.test.ts` — V1–V26 on a fake transport and a
  fake workspace; tidy's cases.
- End to end: the stress check's `voice` step (`pnpm test:e2e:stress`, knob
  `voices`) points the gateway at a fake realtime provider, saves a key in
  Settings, starts a call from the composer, speaks a request, and checks the
  message the agent got (tidied), the reply handed back, the microphone
  mute, a cancelled `stop_agent` stopping nothing, a real one stopping the
  turn, that the key is in no log or audit record, and that ending the call
  leaves a normal chat.
