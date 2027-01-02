# iMessage

The plugin Nessa ships for text messages: any chat's agent can find a person and
read what was written ([rules](../../../../design/features/gateway/text-messages.md)).

Everything it does is these pieces put together:

| Piece | Here |
| --- | --- |
| Reading messages and contacts | `messages.read.everywhere`, which lets it call `nessa.client.messages` |
| Tools in every chat | `tools` at the top of `manifest.json` ([rules](../../../../design/features/agents/lent-tools.md)) |
| A page in the sidebar or in a pane | `views` in `manifest.json` |

The page reads and never sends. `app/desk.ts` holds what is open, `app/thread.ts`
groups its messages, `app/faces.ts` fetches the photos, `app/page.ts` draws it, and
`app/words.ts` says it. After changing anything here, build and test
it from the repository root:

```sh
node packages/nessa-client/examples/imessage/app/build.mjs
pnpm exec vitest run packages/nessa-client/examples/imessage
```

The build writes `index.html`, its size and digest into `manifest.json`, and the
digest of the package into `crates/nessa-apps-core/src/shipped.rs`.
