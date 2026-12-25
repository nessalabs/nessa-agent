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
  published picture is a file the conversation holds under its own digest.

## Requirements

- **CHATIMG-001** [model]: In every interleaving of paste, send, hold, remove, click on a tile drawn earlier, and close, the image view never shows bytes that were let go, and bytes nothing names are let go.
  Model rules: desktop-workspace-chat-image-view#ViewedLive, desktop-workspace-chat-image-view#NothingKept, desktop-workspace-chat-image-view#NamedLive
- **CHATIMG-002**: A sent image is a button; clicking it opens the whole picture in the focus view: one the conversation holds by its reference, with Save, and a pasted one still in the outbox by its URL. Escape closes the view.
  Required scenarios: held-image-opens, pasted-image-opens
- **CHATIMG-003**: A picture an agent published is a button; clicking it opens that exact version whole in the focus view, with Save. It opens by the digest its card shows, so the view always shows the bytes the card painted.
  Required scenarios: published-picture-opens-its-version
- **CHATIMG-004**: The workspace store keeps a pasted image's bytes while the image view shows them, even after the conversation takes the message, lets them go when the view closes, and refuses to open bytes nothing names any more.
  Required scenarios: pasted-image-survives-hold, stale-tile-refused
- **CHATIMG-005**: Text an agent or another person wrote cannot make the window ask a web address for a picture. A Markdown image on another host is drawn as a button with its description and that host, and only pressing it asks for the picture, without a referrer; the press covers that one address. One that will not load says so and can be pressed again. A picture on the window's own address, or held in the text itself as `data:`, is drawn at once. This holds for every place that draws Markdown (chats, a turn's work, sent messages, tasks, GitHub comments, decisions, artifacts read or edited, artifact merges, a chat's outputs, a file's own window, an attachment's preview); lint rules keep each of them on the pieces in `agent-markdown.tsx`. Editing an artifact keeps a picture's address in its Markdown, loaded or not.
- **CHATIMG-006**: No icon of a site is asked for because a text or a tool step names the site. A web link in Markdown carries a plain globe, and a step on a web page shows the site's icon only when the browser view already holds it.

A picture's address, or a host name, can carry what the agent has read, so asking for either sends it out with nobody having chosen to. The window's page policy lets pictures come from any `https:` address and does not stop this. Nessa UI's `MermaidDiagram` refuses a diagram that would ask for one.

## Plan

- [x] `model` `ChatImageView.tla` with three negative controls; the chat details card model gains the image view kind and its replay maps it.
- [x] `view` `kind: "image"` in the focus view slot; `ChatImage` shows the picture through the kit's `FilePreview`.
- [x] `tiles` Sent images use the kit's `ChatAttachmentTile` with `onOpen`; published pictures are buttons that open the image view by their digest.
- [x] `bytes` The open image view names its URL in `namedImageUrls`; `openView` refuses a URL nothing names.
- [x] `eval` Stories `chat-image-open.ts` and `chat-image-published.ts`.

## Adversarial review

Round 2 found that opening a published picture in Outputs keyed it by file
name, while the card shows one digest, and opened nothing for a picture
outside the listed page of outputs. Published pictures now open in the image
view by the digest the card painted. (The gateway keeps one card per name, so
two versions never show at once; the story checks one publish.)
The visual review found the tiles had no focus ring (a workspace-wide
`:focus-visible` reset outranks the kit's), hover or press state; the
transcript styles now give both buttons the artifact chip's states.

## Verification

- Model and controls: `docs/state/tla/services/desktop/workspace/ChatImageView.tla`, `scripts/state-docs/probes/chat-image-view.mjs`.
- `src/conversation/ui/message-images.test.tsx` (CHATIMG-002, CHATIMG-003).
- `src/desktop/workspace/ui/transcript/message-attachments.test.tsx` (CHATIMG-002 held and pasted, through the store).
- `src/desktop/workspace/application/usecases/draft-images.test.ts` (CHATIMG-004).
- `src/conversation/ui/agent-markdown.test.tsx`, `src/desktop/workspace/ui/transcript/remote-images.test.tsx`, `src/panel/ui/attachment-preview-markdown.test.tsx` (CHATIMG-005, CHATIMG-006). The document editor cannot run in these tests; that it hands every picture to its host and keeps the address is Nessa UI's `HostDrawnImages` story.
- `src/desktop/workspace/adapters/favicon-site-icon.test.tsx` (CHATIMG-006 for a step).
- `verification/eval/desktop/stories/chat-image-open.ts`, `verification/eval/desktop/stories/chat-image-published.ts`.
