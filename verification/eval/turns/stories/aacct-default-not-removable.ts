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
    const client = await people.owner.app()
    const accounts = client.agents
    const listedDefault = (await accounts.listAccounts()).items.find(
      (one) => one.agent === "codex" && one.accountId === "default",
    )
    assert.ok(listedDefault, "codex lists no default account")
    await assert.rejects(
      accounts.deleteAccount({
        agent: "codex",
        accountId: "default",
        ifRevision: listedDefault.revision,
      }),
      {
        code: "not_allowed",
      },
    )
    const work = await accounts.addAccount(
      { agent: "codex", label: "Work", kind: "folder" },
      { requestId: randomUUID() },
    )
    const home = await accounts.addAccount(
      { agent: "codex", label: "Home", kind: "folder" },
      { requestId: randomUUID() },
    )
    const key = await accounts.addAccount(
      { agent: "claude", label: "Key", kind: "apiKey" },
      { requestId: randomUUID() },
    )
    await assert.rejects(
      accounts.deleteAccount({
        agent: "codex",
        accountId: home.accountId,
        ifRevision: home.revision + 7,
      }),
      {
        code: "revision_moved",
      },
    )
    for (const row of [home, key]) {
      const removing = await accounts.deleteAccount({
        agent: row.agent,
        accountId: row.accountId,
        ifRevision: row.revision,
      })
      assert.equal(removing.state, "removing")
      assert.equal(removing.revision, row.revision + 1)
    }
    const left = await waitFor(
      async () => (await accounts.listAccounts()).items,
      (listed) =>
        !listed.some(
          (one) => one.accountId === home.accountId || one.accountId === key.accountId,
        ),
      abort,
      "the removed accounts to leave the list",
    )
    for (const row of [home, key])
      assert.ok(
        !left.some((one) => one.accountId === row.accountId),
        `${row.accountId} is still listed`,
      )
    assert.ok(
      left.some((one) => one.accountId === work.accountId),
      "removing one account removed another",
    )
    assert.ok(left.some((one) => one.agent === "codex" && one.accountId === "default"))
    const folders = (await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)).map(
      (row) => row.value.id,
    )
    assert.ok(
      !folders.includes(home.accountId),
      `${home.accountId}'s folder outlived its removal`,
    )
    assert.ok(folders.includes(work.accountId))
  },
)
