import assert from "node:assert/strict"
import { gateway, mock, person, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { libraryRows } from "../library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

const EXPIRY_LEAD_MS = 4_000
const EXPIRY_WAIT_MS = 15_000

export default story(
  {
    rule: "LIBRARY-005",
    scenario: "drops-expired-share",
    needs: ["world.local", "people.many", "agent.mock", "artifact.library"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }), reader: person() },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.client()
    const reader = await people.reader.client()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish the report",
      [writeFile("outputs/report.md", "# Report\n"), publish("outputs/report.md")],
      "published the report",
      abort,
    )
    await waitFor(
      () => libraryRows(owner),
      (read) => read.rows.length === 1 && read.whole,
      abort,
      "the report to be listed",
    )

    await owner.calls.sharing.setShare(
      {
        resource: { kind: "conversation", id: chat },
        subject: { kind: "person", id: people.reader.principalId },
        access: "read",
        endsAtMs: world.clock.wallNow() + EXPIRY_LEAD_MS,
      },
      { requestId: `${chat}-until` },
    )
    assert.deepEqual(
      (await libraryRows(reader)).rows.map((row) => [row.name, row.reach]),
      [["report.md", "share"]],
      "the share lists the report while it lasts",
    )
    await waitFor(
      () => libraryRows(reader),
      (read) => read.rows.length === 0,
      AbortSignal.any([abort, AbortSignal.timeout(EXPIRY_WAIT_MS)]),
      "the Library to stop listing the report once the share's end time passes",
    )
  },
)
