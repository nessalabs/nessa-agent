import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { gateway, mock, story, waitFor } from "../../src/index.ts"
import {
  ACCOUNT_FOLDERS,
  agentAccounts,
  type AccountFolder,
} from "../records/agent-accounts.ts"

export default story(
  {
    rule: "AACCT-005",
    scenario: "default-not-removable",
    needs: ["world.local", "records.read"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [agentAccounts],
    },
  },
  async ({ world, people, abort }) => {
    const client = await people.owner.client()
    const accounts = client.agentAccounts
    const listedDefault = (await accounts.list()).accounts.find(
      (one) => one.agent === "codex" && one.id === "default",
    )
    assert.ok(listedDefault, "codex lists no default account")
    await assert.rejects(accounts.remove("codex", "default", listedDefault.revision), {
      code: "forbidden",
    })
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
    }
    const left = await waitFor(
      async () => (await accounts.list()).accounts,
      (listed) => !listed.some((one) => one.id === home.id || one.id === key.id),
      abort,
      "the removed accounts to leave the list",
    )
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
  },
)
