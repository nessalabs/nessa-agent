import assert from "node:assert/strict"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import { openChat, runTurn } from "../artifacts.ts"
import { listedRows, listingFile, owed } from "../library.ts"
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
    const listing = listingFile(world.server.directory)

    // The drain is held back: the publish commits and its chat stays owed.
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
    assert.equal(owed(listing, chat), true, "the commit left its chat owed")
    assert.deepEqual(listedRows(listing, chat), [], "nothing is listed before a drain")

    // The gateway dies between the commit and any drain of it.
    await world.faults.kill("gateway", "SIGKILL")
    await world.faults.flags.clear()
    await world.faults.restart("gateway")

    const rows = await waitFor(
      () => listedRows(listing, chat),
      (found) => found.length === 1,
      abort,
      "the restarted gateway to list the report",
    )
    assert.equal(rows[0]?.name, "report.md")
    assert.equal(rows[0]?.version, 1)
    await waitFor(
      () => owed(listing, chat),
      (still) => !still,
      abort,
      "the drain to clear the owed mark",
    )
  },
)
