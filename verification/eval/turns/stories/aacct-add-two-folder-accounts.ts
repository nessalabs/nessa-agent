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
    const accounts = client.agents
    const described = (await client.agents.listDetails()).items.map((agent) => agent.name)
    assert.ok(described.length > 0, "the gateway describes no agent")
    const listed = (await accounts.listAccounts()).items
    for (const agent of described)
      assert.ok(
        listed.some((row) => row.agent === agent && row.accountId === "default"),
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
    assert.notEqual(work.accountId, home.accountId, "two adds answered one account")
    const folders = await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)
    for (const made of [work, home]) {
      const folder = folders.find(
        (row) => row.value.agent === "codex" && row.value.id === made.accountId,
      )
      assert.ok(folder, `${made.accountId} has no folder`)
      assert.equal(folder.value.mode, 0o700, `${made.accountId}'s folder is not private`)
    }
    const key = await accounts.addAccount(
      { agent: "claude", label: "Key", kind: "apiKey" },
      { requestId: randomUUID() },
    )
    await assert.rejects(
      accounts.getAccountSignInCommand({ agent: "claude", accountId: key.accountId }),
      {
        code: "invalid_request",
      },
    )
  },
)
