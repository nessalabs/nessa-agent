import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { chatRows } from "../library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBRARY-001",
    scenario: "listed-after-a-kill",
    needs: ["world.local", "agent.mock", "artifact.library"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const chat = await openChat(owner)
    await runTurn(
      owner,
      world.agent("codex"),
      chat,
      "publish a report",
      [writeFile("outputs/report.md", "# Report\n"), publish("outputs/report.md")],
      "published the report",
      abort,
    )
    const listed = async (person: typeof owner) => {
      const { rows, whole } = await chatRows(person, chat)
      assert.equal(whole, true)
      return rows.map((row) => [row.name, row.version])
    }
    assert.deepEqual(await listed(owner), [["report.md", 1]], "listed once answered")

    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.restart("gateway")
    const restarted = await people.owner.app()
    assert.deepEqual(
      await listed(restarted),
      [["report.md", 1]],
      "and still listed, once, after the gateway was killed",
    )
  },
)
