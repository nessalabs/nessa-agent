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
    const client = await people.owner.app()
    const accounts = client.calls.agents
    const described = (await client.calls.agents.listDetails()).agents.map(
      (agent) => agent.name,
    )
    assert.ok(described.length > 0, "the gateway describes no agent")
    const listed = (await accounts.listAccounts()).accounts
    for (const agent of described)
      assert.ok(
        listed.some((row) => row.agent === agent && row.id === "default"),
        `${agent} lists no default account`,
      )
    const work = await accounts.addAccount(
      { agent: "codex", label: "Work", kind: "folder" },
      { requestId: randomUUID() },
    )
    const home = await accounts.addAccount(
      { agent: "codex", label: "Home", kind: "folder" },
      { requestId: randomUUID() },
    )
    assert.notEqual(work.id, home.id, "two adds answered one account")
    const folders = await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)
    for (const made of [work, home]) {
      const folder = folders.find(
        (row) => row.value.agent === "codex" && row.value.id === made.id,
      )
      assert.ok(folder, `${made.id} has no folder`)
      assert.equal(folder.value.mode, 0o700, `${made.id}'s folder is not private`)
    }
    const key = await accounts.addAccount(
      { agent: "claude", label: "Key", kind: "apiKey" },
      { requestId: randomUUID() },
    )
    await assert.rejects(
      accounts.getAccountSignInCommand({ agent: "claude", id: key.id }),
      {
        code: "invalid_request",
      },
    )
  },
)
