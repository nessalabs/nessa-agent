import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { isAbsolute } from "node:path"
import { gateway, story } from "../../src/index.ts"
import {
  ACCOUNT_AGENTS,
  ACCOUNT_FOLDERS,
  accountFolders,
  type AccountFolder,
} from "../records/agent-account-folders.ts"

export default story(
  {
    rule: "AACCT-001",
    scenario: "add-two-folder-accounts",
    needs: ["world.local", "records.read", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: ACCOUNT_AGENTS,
      records: [accountFolders],
    },
  },
  async ({ world, people }) => {
    const client = await people.owner.client()
    try {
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
      const signIn = await accounts
        .signInCommand("codex", work.id)
        .catch((error: { code?: string }) => {
          assert.equal(error.code, "agent_not_installed", String(error))
          return undefined
        })
      if (signIn !== undefined) {
        const folder = folders.find((row) => row.value.id === work.id)?.value.path
        assert.ok(isAbsolute(signIn.program), `${signIn.program} is not absolute`)
        assert.deepEqual(signIn.args, ["login"])
        assert.deepEqual(
          signIn.environment.map((variable) => [variable.name, variable.value]),
          [["CODEX_HOME", folder]],
        )
      }
      await assert.rejects(accounts.signInCommand("codex", "default"), {
        code: "forbidden",
      })
    } finally {
      client.close()
    }
  },
)
