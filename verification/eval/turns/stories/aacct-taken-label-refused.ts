import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "AACCT-001",
    scenario: "taken-label-refused",
    needs: ["world.local"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ people }) => {
    const client = await people.owner.client()
    const accounts = client.agentAccounts
    await accounts.add("codex", "Work", "folder", randomUUID())
    await assert.rejects(accounts.add("codex", "Work", "folder", randomUUID()), {
      code: "label_taken",
    })
    const labels = (await accounts.list()).accounts
      .filter((row) => row.agent === "codex")
      .map((row) => row.label)
    assert.equal(labels.filter((label) => label === "Work").length, 1)
  },
)
