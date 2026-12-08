import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, story } from "../../src/index.ts"
import { ACCOUNT_AGENTS } from "../records/agent-account-folders.ts"
import { realTimer } from "../../src/time.ts"
import {
  ACCOUNT_FOLDERS,
  accountFolders,
  type AccountFolder,
} from "../records/agent-account-folders.ts"

const LOOKS = 100

export default story(
  {
    rule: "AACCT-005",
    scenario: "default-not-removable",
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
      await assert.rejects(accounts.remove("codex", "default", 0), { code: "forbidden" })
      const work = await accounts.add("codex", "Work", "folder", randomUUID())
      const home = await accounts.add("codex", "Home", "folder", randomUUID())
      const key = await accounts.add("claude", "Key", "apiKey", randomUUID())
      await assert.rejects(accounts.remove("codex", home.id, home.revision + 7), {
        code: "revision_conflict",
      })
      for (const row of [home, key]) {
        const removing = await accounts.remove(row.agent, row.id, row.revision)
        assert.equal(removing.state, "removing")
        assert.equal(removing.revision, row.revision + 1)
        const again = await accounts
          .remove(row.agent, row.id, row.revision)
          .catch((error: { code?: string }) => {
            assert.equal(error.code, "account_not_found", String(error))
            return undefined
          })
        if (again !== undefined) assert.equal(again.id, row.id)
      }
      let left = (await accounts.list()).accounts
      for (let look = 0; look < LOOKS; look += 1) {
        if (!left.some((one) => one.id === home.id || one.id === key.id)) break
        await realTimer().sleep(100)
        left = (await accounts.list()).accounts
      }
      for (const row of [home, key])
        assert.ok(!left.some((one) => one.id === row.id), `${row.id} is still listed`)
      assert.ok(
        left.some((one) => one.id === work.id),
        "removing one account removed another",
      )
      assert.ok(left.some((one) => one.agent === "codex" && one.id === "default"))
      const folders = (await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)).map(
        (row) => row.value.id,
      )
      assert.ok(!folders.includes(home.id), `${home.id}'s folder outlived its removal`)
      assert.ok(folders.includes(work.id))
    } finally {
      client.close()
    }
  },
)
