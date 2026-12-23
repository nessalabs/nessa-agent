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
    const client = await people.owner.app()
    const accounts = client.calls.agents
    await accounts.addAccount(
      { agent: "codex", label: "Work", kind: "folder" },
      { requestId: randomUUID() },
    )
    await assert.rejects(
      accounts.addAccount(
        { agent: "codex", label: "Work", kind: "folder" },
        { requestId: randomUUID() },
      ),
      {
        code: "label_taken",
      },
    )
    const labels = (await accounts.listAccounts()).accounts
      .filter((row) => row.agent === "codex")
      .map((row) => row.label)
    assert.equal(labels.filter((label) => label === "Work").length, 1)
  },
)
