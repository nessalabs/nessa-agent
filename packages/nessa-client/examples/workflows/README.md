# Workflows

The plugin Nessa ships for workflows: say what should happen and an agent
writes it, or build it by dragging; run it, watch it, and
answer when it is your turn ([rules](../../../../design/features/gateway/workflows.md)).

The runs and the schedules live in Nessa, not here, so they go on while this page is closed. Everything
the page does is these pieces put together:

| Piece | Here |
| --- | --- |
| A page in the sidebar or in a pane | `views` in `manifest.json` |
| Workflows and their runs | `workflows.change.everywhere`, which lets the page call `nessa.client.workflows` |
| An agent that writes a workflow | `sessions.change`, for a chat in the plugin's own project; the agent has Nessa's workflow tools as far as the plugin's own right reaches |
| Starting by itself, once or on a cron | `starts` in what the page saves; Nessa starts it with the right of who saved it last, here this plugin |
| Showing that chat | `window.change` |

| Folder | What is in it |
| --- | --- |
| `app/desk.ts` | What is open, saving it, and following a run |
| `app/writers.ts` | Asking an agent, and following it until its turn ends |
| `app/model/` | Pure: changing a workflow, places on the map, which lines are lit, the words, when it starts |
| `app/screen/` | The map, the cards and the Script panel |

The page calls Nessa with the client Nessa puts in it, `window.nessa`
([In a plugin's page](../../README.md#in-a-plugins-page)). After changing anything
under `app/`, build and test it from the repository root:

```sh
node packages/nessa-client/examples/workflows/app/build.mjs
pnpm exec vitest run packages/nessa-client/examples/workflows
```

The build writes `index.html`, its size and digest into `manifest.json`, and the
digest of the package into `crates/nessa-apps-core/src/shipped.rs`.
