# Open chat images when clicked

## User intent

Saurav, 2026-12-13: "when I click on that image, it doesn't show me anything
in the chat. Can you see why?" A picture in a desktop chat, one the person sent
or one an agent published, opens whole when clicked.

Sources:

- [Open a chat image in the focus view](../../../docs/state/services/desktop/workspace/chat-image-view.md)
  owns the image view's bytes and the model.
- [Open the chat details card and a focus view](../../../docs/state/services/desktop/workspace/chat-details-card-and-focus-view.md)
  owns the one focus view slot the image view uses.

## Observations and assumptions

- The window is the gateway's web window in Chromium with a mock agent.
- A sent image reaches the desktop either as the pasted bytes (while its
  message is in the outbox) or as a reference the conversation holds. A
  published picture is a published file, which Outputs already shows.

## Requirements

- **CHATIMG-001** [model]: In every interleaving of paste, send, hold, remove, click on a tile drawn earlier, and close, the image view never shows bytes that were let go, and bytes nothing names are let go.
  Model rules: desktop-workspace-chat-image-view#ViewedLive, desktop-workspace-chat-image-view#NothingKept, desktop-workspace-chat-image-view#NamedLive
- **CHATIMG-002**: A sent image the conversation holds is a button; clicking it opens the whole picture in the focus view, with Save, and Escape closes it.
  Required scenarios: held-image-opens
- **CHATIMG-003**: A picture an agent published is a button; clicking it opens Outputs with that file active.
  Required scenarios: published-picture-opens-outputs
- **CHATIMG-004**: The workspace store keeps a pasted image's bytes while the image view shows them, even after the conversation takes the message, lets them go when the view closes, and refuses to open bytes nothing names any more.
  Required scenarios: pasted-image-survives-hold, stale-tile-refused

## Plan

- [x] `model` `ChatImageView.tla` with three negative controls; the chat details card model gains the image view kind and its replay maps it.
- [x] `view` `kind: "image"` in the focus view slot; `ChatImage` shows the picture through the kit's `FilePreview`.
- [x] `tiles` Sent images use the kit's `ChatAttachmentTile` with `onOpen`; published pictures are buttons that open Outputs.
- [x] `bytes` The open image view names its URL in `namedImageUrls`; `openView` refuses a URL nothing names.
- [x] `eval` Stories `chat-image-open.ts` and `chat-image-published.ts`.

## Verification

- Model and controls: `docs/state/tla/services/desktop/workspace/ChatImageView.tla`, `scripts/state-docs/probes/chat-image-view.mjs`.
- `src/conversation/ui/message-images.test.tsx` (CHATIMG-002, CHATIMG-003).
- `src/desktop/workspace/application/usecases/draft-images.test.ts` (CHATIMG-004).
- `verification/eval/desktop/stories/chat-image-open.ts`, `verification/eval/desktop/stories/chat-image-published.ts`.
