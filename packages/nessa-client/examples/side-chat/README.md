# Side chat

The plugin Nessa ships for starting a side chat: a chat that
opens beside another and knows what was said in it, so a question can be asked
without adding to the first chat
([rules](../../../../design/features/desktop/side-chat.md)).

It is also the smallest example of a plugin that adds a command. Everything it
does is these pieces put together:

| Piece | Here |
| --- | --- |
| A view that opens beside | `views` in `manifest.json` |
| A command on a chat | `commands` in `manifest.json`; `nessa.onCommand` tells the page which chat |
| Full chat access | `chats.change.everywhere`, which lets the page call `nessa.client.conversation.fork` |
| Opening a chat in the page's place | `nessa.open` with `opens: "here"`, which `workspace.change` allows |

The page calls Nessa with the client Nessa puts in it, `window.nessa`
([In a plugin's page](../../README.md#in-a-plugins-page)).

`index.html` is written by hand. After changing it, format it and pack it from
the repository root:

```sh
pnpm exec prettier --write packages/nessa-client/examples/side-chat
node packages/nessa-client/examples/side-chat/pack.mjs
```

The page imports nothing, so `pack.mjs` writes the longest title a chat may have
into it, from the client's generated bounds. It then writes the page's size and
digest into `manifest.json`, and the manifest's digest into
`crates/nessa-apps-core/src/shipped.rs`. Raise `packageVersion` when a version
that was released changes.
