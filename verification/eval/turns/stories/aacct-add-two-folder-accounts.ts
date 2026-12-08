import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story } from "../../src/index.ts"
import {
  ACCOUNT_FOLDERS,
  agentAccounts,
  type AccountFolder,
} from "../records/agent-accounts.ts"

export default story(
  {
    rule: "AACCT-001",
    scenario: "add-two-folder-accounts",
    needs: ["world.local", "records.read"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [agentAccounts],
    },
  },
  async ({ world, people }) => {
    const client = await people.owner.client()
    const accounts = client.agentAccounts
    const described = (await client.agents.describe()).agents.map((agent) => agent.name)
    assert.ok(described.length > 0, "the gateway describes no agent")
    const listed = (await accounts.list()).accounts
    for (const agent of described)
      assert.ok(
        listed.some((row) => row.agent === agent && row.id === "default"),
        `${agent} lists no default account`,
      )
    const work = await accounts.add("codex", "Work", "folder", randomUUID())
    const home = await accounts.add("codex", "Home", "folder", randomUUID())
    assert.notEqual(work.id, home.id, "two adds answered one account")
    const folders = await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)
    for (const made of [work, home]) {
      const folder = folders.find(
        (row) => row.value.agent === "codex" && row.value.id === made.id,
      )
      assert.ok(folder, `${made.id} has no folder`)
      assert.equal(folder.value.mode, 0o700, `${made.id}'s folder is not private`)
    }
    await assert.rejects(accounts.signInCommand("codex", work.id), {
      code: "agent_not_installed",
    })
    await assert.rejects(accounts.signInCommand("codex", "default"), {
      code: "forbidden",
    })
    const key = await accounts.add("claude", "Key", "apiKey", randomUUID())
    await assert.rejects(accounts.signInCommand("claude", key.id), {
      code: "invalid_request",
    })
  },
)
