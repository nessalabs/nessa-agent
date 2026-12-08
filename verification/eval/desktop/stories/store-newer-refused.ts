import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import {
  CURRENT_METADATA,
  conversationRows,
  schemaVersion,
  writeAtVersion,
} from "../stores.ts"

export default story(
  {
    rule: "GWSTART-002",
    scenario: "newer-store-refused",
    needs: ["world.local", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ world }) => {
    const directory = world.server.directory
    await world.faults.kill("gateway", "SIGTERM")
    const path = writeAtVersion(directory, "newer", CURRENT_METADATA + 1)
    const started = await world.server.run(["server"], { timeoutMs: 30_000 })
    assert.notEqual(
      started.status,
      0,
      "a gateway does not start on a newer build's chats",
    )
    assert.notEqual(
      started.status,
      null,
      `the gateway kept running on a newer build's chats: ${started.stderr.slice(-400)}`,
    )
    assert.match(
      started.stderr,
      new RegExp(
        `schema version ${CURRENT_METADATA + 1}, and this build reads only ${CURRENT_METADATA}`,
      ),
      "the gateway says it found a newer build's chats",
    )
    assert.equal(
      schemaVersion(path),
      CURRENT_METADATA + 1,
      "the newer file keeps its version",
    )
    assert.equal(conversationRows(path), 1, "the newer file keeps its rows")
  },
)
