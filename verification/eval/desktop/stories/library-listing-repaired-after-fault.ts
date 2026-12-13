import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { chatRows } from "../library.ts"
import { publish, writeFile } from "../steps/artifacts.ts"

export default story(
  {
    rule: "LIBRARY-002",
    scenario: "repaired-after-fault",
    needs: ["world.local", "agent.mock", "fault.flags"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world, people, abort }) => {
    const owner = await people.owner.app()
    const agent = world.agent("codex")
    const chat = await openChat(owner)

    await world.faults.flags.set(["artifact-drain-held"])
    await runTurn(
      owner,
      agent,
      chat,
      "publish a report while the listing's drain is held",
      [writeFile("outputs/report.md", "# Report\n"), publish("outputs/report.md")],
      "published the report",
      abort,
    )
    assert.equal(
      (await owner.conversation.read(chat)).artifacts?.some(
        (each) => each.name === "report.md",
      ),
      true,
      "the publish committed",
    )
    const held = await chatRows(owner, chat)
    assert.equal(
      held.whole,
      false,
      "the commit left its chat owed, so the Library is not whole",
    )
    assert.deepEqual(held.rows, [], "nothing is listed before a drain")

    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.flags.clear()
    await world.faults.restart("gateway")

    const restarted = await people.owner.app()
    const { rows } = await waitFor(
      () => chatRows(restarted, chat),
      (read) => read.rows.length === 1 && read.whole,
      abort,
      "the restarted gateway to list the report, whole",
    )
    assert.equal(rows[0]?.name, "report.md")
    assert.equal(rows[0]?.version, 1)
  },
)
