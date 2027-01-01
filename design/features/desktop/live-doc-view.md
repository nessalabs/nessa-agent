# A live document in the window

## User intent

Someone opens a document in the app while others have it open. They see who is
there and where each person writes, press Edit, and type along. Where a document
can't be shared live, it opens and edits as it did before. They always know
whether they can type and whether something they typed was not saved.

## Sources

- Saurav, 2026-12-22 08:04Z: the Nessa Cloud build, with live documents.
- Saurav, 2026-12-22 07:41Z and 07:42Z: soft cursors with a ball on top, a name
  that shrinks into the ball, and avatars stacked close with +N, where a click
  lists everyone.
- The mock, "Shared doc", "Editing together": the avatars stand between Edit and
  Share, and the document keeps its Edit button.
- [A window's end of a live document](live-doc-session.md) owns saving and
  joining again. [Live documents](../gateway/live-docs.md) owns the gateway's
  end. The editor and its cursors are in nessa_ui (`LiveDocumentEditor`).

## Observations

- The gateway says whether a document can be live only when it is joined. A
  gateway without live documents, a file that isn't Markdown and a document the
  live side doesn't know all refuse the first join.
- An edit made the old way waits as a draft on this device until it is saved.
- The gateway may answer the first join late or not at all: the document is
  full, the connection is gone, or the gateway is busy.
- A new version of a live document says nothing new to someone who has it open:
  its text was already there.

```mermaid
stateDiagram-v2
    [*] --> Opening
    Opening --> Shared: joined
    Opening --> Alone: can't be live, or no answer in 10 seconds
    Opening --> Over: no access, deleted
    Opening --> Drafting: a draft waits on this device
    Drafting --> Opening: draft finished, and Edit let go
    Shared --> Shared: connection lost or back, may write or not
    Shared --> Over: no access, deleted, stopped
    Alone --> [*]
    Over --> [*]
```

| State | What the person sees |
| --- | --- |
| Opening | The newest saved text, for reading. Edit can be pressed, and typing starts once it is joined. |
| Shared | The live text, everyone else's caret and their avatars. Edit is there only for someone who may write. |
| Shared, not connected | The same, and "Reconnecting…" in the toolbar. Typing goes on and is saved later. |
| Alone | The view and the editing from before, with drafts. |
| Over | The reason in place of the text. |

A draft that waits on this device is finished first, the old way ("Drafting").
Saving it does not take the editor away from someone who is still typing: the
document opens live once they press Done. A document that was joined stays live
whatever drafts appear for it elsewhere in the window.

"Can't be live" means that the gateway refused before it ever let this window
in. Once it did, a later refusal is an end. The ten seconds count from the first
try and don't start again when a new version is shown.

## Who owns what

| Fact | Owner |
| --- | --- |
| Whether this view is live, may be typed in, or is over | `src/desktop/live-docs/model/shown.ts` |
| Whether the document can be live at all, and how long to wait for that | `adapters/gateway/doc-session.ts` |
| Whether the editor takes typing right now | nessa_ui's live state, which also knows whether Edit is pressed |
| The live text, carets and people | nessa_ui's `LiveDocumentEditor` |
| What is not saved, and why | the delivery behind `DocSession` |
| Which gateway has the document | the session's qualified id, as for every other artifact read |
| Which text and version is shown, and what is saved from it | `artifact-document.tsx`: one text and one file, which copying, both save buttons, comments and questions to the agent all use |
| The title of the text shown | `src/desktop/workspace/model/first-line.ts`; the title of a saved version is the artifact store's (ARTSTORE-030) |
| Which version a comment is about | `src/desktop/workspace/model/comment-place.ts` |
| The words | `src/desktop/live-docs/ui/words.ts` |

## Requirements

- **LIVEUI-001**: A document that was joined once never falls back to the old way of editing, and one that can't be live, or isn't joined within 10 seconds, always does. Access that ends is not that: it ends the view, also before the first join was read. After it is over nothing brings it back in that view.
  Required scenarios: every-order, ended-while-opening, refused-first, no-answer, one-wait, joined-in-time, newest-while-opening, a-draft-from-elsewhere
- **LIVEUI-002**: A person can type only while the document is joined, they pressed Edit, and they may write. Losing the connection does not stop them.
  Required scenarios: read-only, no-chat, typing-while-away, type-with-others-read-only-away-and-closed, the-same-in-webkit
- **LIVEUI-003**: A draft on this device is finished the old way before the document opens live.
  Required scenarios: a-draft-first, saved-while-typing
- **LIVEUI-004**: Everyone else in the document is shown beside Share, a person once, and nothing is shown when no one else is there. What one person types shows in the other's window, and it is a version of the document once both have closed it.
  Required scenarios: two-windows-on-a-gateway
- **LIVEUI-005**: Typing that can't be saved is told in a message, also when the document was closed already.
  Required scenarios: told-after-closing, a-refusal-that-passed
- **LIVEUI-006**: A document whose access ended or that was deleted shows the reason and none of its text.
  Required scenarios: access-ends, access-ends-while-opening, deleted
- **LIVEUI-007**: The outline, copying, saving as a file and comments use the live text. A copy that fails is told. Selected text can be commented on, and the agent asked about it, while reading and while editing. A comment names a version that has its passage: the one it was started on when that has the passage, and otherwise one that is saved when the comment is sent. When none can be saved, or the passage changed before it was sent, or can't be found in the text, the person is told and keeps the words they wrote, also when they closed the document meanwhile. The same holds for a question to the agent. Its highlight stays on that passage when words nearby change, and goes when the passage does.
  Required scenarios: outline-follows, comment-while-typing, comment-not-sent, comment-while-editing, copies-what-is-shown, a-copy-that-failed, the-same-passage, the-version-it-was-started-on
- **LIVEUI-008**: A document's title is the first line on the screen as it is typed, in the view, its tab and its kept name, before any version is saved, unless someone gave the document a name. The Library and other windows show it once a version is saved.
  Required scenarios: as-it-is-typed, a-given-name, title-while-typing

## Decisions

- **The first join decides.** The window asks nothing else to learn whether a
  document can be live. Someone who presses Edit before the answer sees
  "Connecting…" and types a moment later.
- **Done makes no version by itself.** The gateway makes one when the last
  person who can write leaves, every five minutes while they type, and when a
  comment needs one (DOCWIRE-012).
- **A comment saves a version when it is sent, not when text is selected,** so
  a comment that is never sent leaves nothing behind.
- **The window works out the title of the text it shows.** Waiting for the
  gateway would show the old title until a version is saved. The gateway's
  answer says whether the document was given a name, which the text can't tell.
- **A document that is over shows no text,** also when it only stopped working,
  since the window can't tell what is still true of it. Opening it again joins
  again.
- **Only the person's own words are said to be lost.** The message names the
  document, because it can come after it was closed.

- **A live document takes no pictures yet.** The live text can't hold one, so
  the editor has no picture button. The old way of editing keeps it.
- **No faces while it says "Reconnecting…",** since no one else is known to be
  there then. A narrow toolbar shows one face, and Share without its word.

## Verification

- `model/shown.test.ts` walks every order of joins, access, connection and
  endings, and six planted mistakes must each be caught.
- `workspace/ui/artifacts/live-artifact.test.tsx` runs the document view with a
  live document that the test speaks for.
- `verification/eval/desktop/live-doc-window.ts` types in a real browser in the
  sample window: `?cloud=doc-live&liveDoc=<alone|together|reading|away|outline|closed>`.
- `verification/eval/desktop/stories/live-doc-comment-while-editing.ts` and
  `live-doc-title-while-typing.ts` type in a real browser on a real gateway.
- `verification/eval/desktop/stories/live-doc-two-people.ts` publishes a
  document from a chat and opens it in two windows on a real gateway.
