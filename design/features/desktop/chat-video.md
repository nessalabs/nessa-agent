# Video in a chat

## User intent

Saurav, 2026-12-29: "i want agents to be able to include video in the chat
transcripts". "if I ask agents to show me a change or explain me something,
then they can produce videos and then just show me in right in the chat, and I
don't have to go anywhere else." "what changed in this PR, they can show me
that. And we should include that in [...] that view, like what's in the chat."

Issue `#3268`.

## Observations and assumptions

- An agent already shows a file with `publish_file`
  ([Publishing files](publish-file.md)), up to 64 MiB. The chat holds its bytes
  and the window reads them whole and checks them against their digest before
  it uses them. A video needs no second way in.
- What plays is up to the browser engine. The Mac app's WebKit plays H.264 with
  yuv420p in an MP4; it does not play every video a tool can write.
- Checked by hand on macOS 26.6 (2026-12-29), a page served as the app's own
  scheme in a WKWebView with the app's content policy: H.264 videos of 3 MB and
  22 MB load from an object URL, move to second 6 and play to their end. Without
  `blob:` in `media-src` the same video fails to load.
- A chat can hold many videos, and a long one is large to read over a slow
  connection.

## Decisions

- **A video is a published file that plays in its card.** No new message part,
  tool or gateway call. Whatever shows a published file can play it by its
  media type.
- **The browser's own controls.** Play, sound, seeking and full screen come with
  them, with their keyboard and screen reader support.
- **The bytes stay in the window.** The player reads the checked bytes from an
  object URL, so the app's content policy allows `blob:` media and no new
  origin.
- **The player's box is fixed at 16:9.** Its size is known before the video is,
  so nothing in the chat moves when it arrives. Other shapes are letterboxed.

## Requirements

- **CHATVIDEO-001**: A published `.mp4`, `.m4v`, `.webm` or `.mov` file has a video media type, whatever the case of its extension, and is listed as a video.
  Required scenarios: every-video-extension-is-a-video
- **CHATVIDEO-002**: A video an agent publishes plays in its card in the chat, with controls, and can be moved to any point. It never starts by itself. The card stays inside the transcript column and keeps its height while the video arrives.
  Required scenarios: published-video-plays-in-the-chat, published-video-plays-in-the-chat-in-webkit, a-video-does-not-start-by-itself
- **CHATVIDEO-003**: A video larger than a picture the chat reads by itself (10 MiB) is read only once the person presses Play. It says that it is loading, keeps the keyboard's place, and then starts. It is loaded first and started after that: asked for both at once, WebKit on Linux at times refuses a video it can play.
  Required scenarios: a-large-video-waits-for-play, a-large-video-starts-after-play, a-large-video-starts-after-play-in-webkit, retry-keeps-the-keyboards-place
- **CHATVIDEO-004**: A video the window cannot play says so in its card and can still be saved.
  Required scenarios: an-unplayable-video-says-so
- **CHATVIDEO-005**: The chat's details and Outputs show a video as a video, and it plays when opened there.
  Required scenarios: outputs-lists-and-plays-a-video, outputs-lists-and-plays-a-video-in-webkit
- **CHATVIDEO-006**: `publish_file` tells every agent that a video plays in the chat, which format plays, and that a short one can answer a request to show or explain something.
  Required scenarios: agent-told-of-video
- **CHATVIDEO-007**: The installed app's content policy lets a window play media from its own object URLs and from no other new place.
  Required scenarios: policy-allows-held-media
- **CHATVIDEO-008**: The video the person started last, by its controls or by Play, goes on with its sound and place however far they scroll in that chat, and while the agent adds to the same answer. Only the message that holds it is kept, so starting a video in another message lets the first go. A message sent into a running answer moves that answer's files below it, and a video moved this way starts over.
  Required scenarios: a-started-video-goes-on-out-of-sight, a-started-video-goes-on-out-of-sight-in-webkit, a-longer-answer-keeps-its-player, starting-another-video-lets-the-first-go
- **CHATVIDEO-009**: A video the person sent plays in their message as one an agent published does. Their other files stay tiles.
  Required scenarios: sent-video-plays

## Plan

- [x] `unit` CHATVIDEO-001 in `crates/nessa-conversation/src/application/publish_file.rs`.
- [x] `unit` CHATVIDEO-002, CHATVIDEO-003 and CHATVIDEO-004 in
  `src/conversation/ui/published-video.test.tsx`.
- [x] `unit` CHATVIDEO-009 in `src/conversation/ui/message-images.test.tsx`, and in a
  browser in `verification/eval/desktop/stories/simulator-that-folds.ts`.
- [x] `unit` CHATVIDEO-006 in `crates/nessa-agent-tools/src/conversation_tools.rs`.
- [x] `unit` CHATVIDEO-007 in `src/desktop/desktop-csp.test.ts`.
- [x] `eval` CHATVIDEO-002 and CHATVIDEO-005 in
  `verification/eval/desktop/stories/chat-video.ts` and `chat-video-outputs.ts`,
  and in WebKit in `chat-video-webkit.ts` and `chat-video-outputs-webkit.ts`,
  with a VP9 file: that Chromium build has no H.264.
- [x] `eval` CHATVIDEO-003 in
  `verification/eval/desktop/stories/chat-video-large.ts` and
  `chat-video-large-webkit.ts`.
- [x] `eval` CHATVIDEO-008 in
  `verification/eval/desktop/stories/chat-video-out-of-sight.ts` and
  `chat-video-out-of-sight-webkit.ts`.
- [x] `unit` CHATVIDEO-008 in
  `src/desktop/workspace/ui/transcript/message-attachments.test.tsx` and
  `watched-row.test.tsx`.

## Verification

- `crates/nessa-conversation/src/application/publish_file.rs`
- `src/conversation/ui/published-video.test.tsx`
- `crates/nessa-agent-tools/src/conversation_tools.rs`
- `src/desktop/desktop-csp.test.ts`
- `verification/eval/desktop/stories/chat-video.ts`
- `verification/eval/desktop/stories/chat-video-outputs.ts`
- `verification/eval/desktop/stories/chat-video-out-of-sight.ts`
- `verification/eval/desktop/stories/chat-video-webkit.ts`
- `verification/eval/desktop/stories/chat-video-outputs-webkit.ts`
- `verification/eval/desktop/stories/chat-video-out-of-sight-webkit.ts`
- `src/desktop/workspace/ui/transcript/message-attachments.test.tsx`
- `src/desktop/workspace/ui/transcript/watched-row.test.tsx`
- `verification/eval/desktop/stories/chat-video-large.ts`
- `verification/eval/desktop/stories/chat-video-large-webkit.ts`
