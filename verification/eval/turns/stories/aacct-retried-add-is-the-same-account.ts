import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"

export default story(
  {
    rule: "AACCT-001",
    scenario: "retried-add-is-the-same-account",
    needs: ["world.local"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
    },
  },
  async ({ people }) => {
    const client = await people.owner.client()
    const accounts = client.agentAccounts
    const attempt = randomUUID()
    const first = await accounts.add("codex", "Home", "folder", attempt)
    const retried = await accounts.add("codex", "Home", "folder", attempt)
    assert.equal(retried.id, first.id, "a retry of one add made a second account")
    await accounts.rename("codex", first.id, "Personal", first.revision)
    const late = await accounts.add("codex", "Home", "folder", attempt)
    assert.equal(late.id, first.id, "a retry after a rename made another account")
    assert.equal(late.label, "Personal", "a retry after a rename undid the rename")
    await assert.rejects(accounts.add("codex", "Elsewhere", "folder", attempt), {
      code: "invalid_request",
    })
    const codex = (await accounts.list()).accounts.filter((row) => row.agent === "codex")
    assert.equal(codex.filter((row) => row.id === first.id).length, 1)
    assert.equal(codex.length, 2, "only default and the one added account are listed")
  },
)
