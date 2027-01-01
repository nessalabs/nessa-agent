# A live document without a connection

## User intent

Someone starts the app on a train. The gateway that has their documents can't be
reached. They find the documents they had open before in the Library, open one,
read it and type in it, as in Linear. When the connection is back, what they
typed is saved and the document goes on live, in the same place, without a
question. Somebody else who takes the computer's disk can read none of it.

## Sources

- Saurav, 2026-12-23 00:26Z, on "you can't open the doc until the app reaches
  your gateway again. Linear opens everything offline": "yes do as a fasst
  followup please like linear".
- [A window's end of a live document](live-doc-session.md) owns saving and
  joining. [A live document in the window](live-doc-view.md) owns what is shown.
- The sync engine's
  [copy to open without a connection](https://github.com/nessalabs/sync-engine/blob/main/docs/design/local-copy.md)
  owns the copy on disk. "What the host has to do" there is met here.

## Observations

- The gateway on this computer needs no connection. This is about documents on
  another gateway, and about one that stopped answering while the window is open.
- A gateway that can't be reached can't say whether access ended. Until it is
  reached again, someone whose access ended can read what is on their disk.
- A Yjs change names its writer by a number, and two writers with one number make
  copies differ for good. Only the gateway gives numbers out. Someone who types
  without a connection needs one that was given out before.
- A plain browser, and for now Linux and Windows, have no keychain that the app
  uses. There nothing is kept, and a document opens as it did before.

## States

```mermaid
stateDiagram-v2
    [*] --> Looking: opened
    Looking --> FromTheCopy: there is a copy, and its key
    Looking --> Waiting: there is none
    FromTheCopy --> Together: the gateway let the window in
    Waiting --> Together: the gateway let the window in
    Together --> Away: the connection is lost
    Away --> Together: let in again
    FromTheCopy --> Over: refused, or somebody else is signed in
    Together --> Over: refused, or somebody else is signed in
    Away --> Over: refused, or somebody else is signed in
    Over --> [*]: the copy is deleted when it was refused
```

| State | What the person sees |
| --- | --- |
| From the copy | The text as this computer knew it last, with what was typed here and is not sent. "Reconnecting…" in the toolbar. They can type if they could before. |
| Others | As in [a live document in the window](live-doc-view.md). |

## Who owns what

| Fact | Owner |
| --- | --- |
| What is in a copy, which copy is current, when copies go to make room | the engine's `Copies` |
| Whether an open document shows its copy or what the gateway gave | `live-docs/model/delivery.ts`: a copy is only shown before the first time the window is let in |
| The key | the gateway, `docs.getPersonKey` ([LIVEDOC-021](../gateway/live-docs.md)) |
| The key while there is no connection | the system's keychain, one entry for each gateway, through the host's `person_key` command |
| The name of a kept document, whether its person could write, and unused writer numbers | `live-docs/adapters/storage/kept-docs.ts`, in a database of its own. The name is locked with the same key |
| Which numbers were given out, and to whom | the gateway's log of the document |
| Whether the person may still have it | the gateway. `adapters/gateway/rechecks.ts` asks, and `access-over.ts` alone says which answers mean no |
| Whether anything of a gateway may be kept here | `adapters/gateway/standings.ts`: a gateway is here, gone, or it can't tell before the SSH hosts were read. `forgetting.ts` puts the question before every key and record that is written |
| Which gateways have a key in the keychain, and which of them are being forgotten | a row for each in the database of `kept-docs.ts`, written before the key and deleted after it, so that a restart goes on with it |
| Which rows the Library shows | `library/model/library-feed.ts` |

## Requirements

- **DOCAWAY-001**: A document that has a copy on this computer opens from it without waiting for the gateway, together with everything typed here that isn't sent yet. Once the gateway lets the window in, the same editor holds the gateway's text and what was typed, each once. A copy read late never replaces what the gateway gave.
  Required scenarios: opened-while-away, every-order, a-late-copy, typed-then-connected, the-same-in-a-browser, the-same-in-webkit
- **DOCAWAY-002**: Someone who could write before can type in a document opened from its copy. They write under a number that the gateway gave to them for this document, and that no window ever used. With no such number left, or if they could only read, they can read.
  Required scenarios: typed-while-away, two-windows-two-numbers, no-number-left, read-only-before
- **DOCAWAY-003**: When the gateway says that the person may not have a document, or that it was deleted, its copy, its name and its numbers are deleted here. After each new connection this is asked for every document kept from that gateway, also for one that nobody has open. A gateway that can't be reached, or can't tell, deletes nothing, and is asked again while it is connected.
  Required scenarios: refused-while-open, refused-while-closed, can-not-tell, asked-again, copy-made-room
- **DOCAWAY-004**: Nothing that is kept can be read without the person's key, and the key is only in the keychain. Without a keychain nothing is kept. When somebody else signs in to that gateway their key takes its place, and when the gateway is removed here its copies, names, numbers and key are deleted. That goes on until it is done, also after a restart, and nothing that was still on its way brings any of it back. A gateway that was removed while the app was closed is found at the next start. While it can't be told whether a gateway is set up here, nothing kept of it is shown, and nothing is deleted.
  Required scenarios: nothing-readable-on-disk, no-keychain, keychain-refuses, somebody-else, gateway-removed, removed-while-closed, only-a-key-left, disk-is-full, briefly-missing, removed-with-a-stuck-keychain, a-late-answer
- **DOCAWAY-005**: For a gateway that can't be reached, the Library shows the documents that can be opened without it, and still finds them by name and by kind. Once the gateway answered, only its own list is shown.
  Required scenarios: listed-while-away, found-by-name, answered-again, no-copy-no-row

The numbers themselves are [LIVEDOC-022](../gateway/live-docs.md).

## Decisions

- **The key is the gateway's, and the keychain remembers it.** A key made on this
  computer would also do. Then the person's own disk would have two keys for one
  document, and signing out would not tell whose key it is. With one key for a
  person, a row in the keychain also says who may read what is kept.
- **An unused number is taken for each opening, and put back only when nothing was
  typed under it.** A number used twice breaks the document for everybody. Four
  are kept, so a document can only be read after typing in it in four starts
  without a connection.
- **An artifact view of a chat that was never listed stays open.** The chats of a
  gateway that is away aren't listed after a restart. When the view closes is
  [LIBRARY-027](../gateway/artifact-library.md#requirements).
- **The keychain waits at most two seconds, and never asks the person.** A slow
  keychain would hold up every document. After that a document opens as if
  nothing were kept. An entry that a build with another signature saved can't be
  read, so what is kept stays closed until the gateway gives the same key again,
  which then replaces the entry ([TOUCHID-002](vault-touch-id.md)).
- **The window asks for the whole text again after a lost connection when it keeps
  a copy.** What the editor lacks is not what the copy lacks.
- **Only documents that were open here are kept.** The Library's other rows, chats
  and pages are not.
- **Nothing is kept of someone else's gateway that shares a document.** After a
  restart the window only learns of that gateway over a connection, so the
  document could not be opened anyway, and nothing would tell when the share ends.
- **A sign-in that is refused changes nothing here.** After every restart a paired
  gateway says "Re-pair required" before anyone asked it, and a credential also
  just runs out. So that is no answer about access. What is kept is asked about at
  the next sign-in, and goes when the gateway is removed.
- **A removal is written down first.** The keychain can refuse or be slow, and the
  app can quit. The mark also stops every window from writing records meanwhile.
- **Keychain requests of a window go one after another, also when nobody waits for
  the answer any more.** Otherwise a slow one could put back a key that was deleted.
- **A document whose chat isn't listed opens without the chat beside it**, and its
  row doesn't offer to go there.
- **The Library lists kept documents only in the whole list**: not inside a
  project or a folder, and not with an app or "Shared with me" chosen. A gateway
  that is away can't say where a document belongs now.

## Cost

Opening reads one copy, `O(p)` for its `p` pieces, at most fifty. The recheck
asks once for each kept document of a gateway, one after another. The Library
opens each kept name once for each gateway that is away.

## Verification

- [x] `test` `src/desktop/live-docs/model/delivery.test.ts`: every order, with a
  copy that is read early, late or never, and an app that is killed. Its negative
  controls show a late copy, and leave out the question for the whole text.
- [x] `test` `src/desktop/live-docs/adapters/gateway/kept-copy.test.ts`,
  `live-docs.test.ts`, `forgetting.test.ts`, `access-over.test.ts`,
  `standings.test.ts`: over the pretended wire.
- [x] `test` `src/desktop/live-docs/adapters/storage/kept-docs.test.ts` and
  `adapters/host/person-keys.test.ts`: the record of a document, and the key.
- [x] `test` `src/desktop/library/model/library-kept.test.ts` and
  `src/desktop/workspace/ui/artifacts/live-artifact.test.tsx`: the rows, and the name.
- [x] `test` `crates/nessa-docs/tests/live/access.rs` and
  `crates/nessa-gateway-cloud/tests/methods/docs.rs`: the unused numbers.
- [x] `test` `src-tauri/tests/doc_keys/requests.rs`: the keychain's port.
- [x] `eval` `live-doc-offline`: a real gateway that is stopped, in Chromium.
- [ ] `eval` `live-doc-offline-webkit`: the same in WebKit, in the last CI round.
