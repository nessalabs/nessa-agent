import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { mkdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { gateway, story } from "../../src/index.ts"
import {
  ACCOUNT_AGENTS,
  ACCOUNT_FOLDERS,
  accountFolders,
  type AccountFolder,
} from "../records/agent-account-folders.ts"

export default story(
  {
    rule: "AACCT-002",
    scenario: "accounts-survive-a-gateway-kill",
    needs: ["world.local", "records.read", "fault.kill", "agent.mock"],
    world: {
      gateway: gateway.local(),
      agents: ACCOUNT_AGENTS,
      records: [accountFolders],
    },
  },
  async ({ world, people }) => {
    const before = await people.owner.client()
    let work
    let home
    try {
      const accounts = before.agentAccounts
      work = await accounts.add("codex", "Work", "folder", randomUUID())
      home = await accounts.add("codex", "Home", "folder", randomUUID())
      await accounts.rename("codex", home.id, "Personal", home.revision)
      await accounts.setDefault("codex", work.id)
    } finally {
      before.close()
    }
    const folders = await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)
    const workFolder = folders.find((row) => row.value.id === work.id)
    assert.ok(workFolder, `${work.id} has no folder`)
    const orphan = join(dirname(workFolder.value.path), "acct_zzzzzzzzzz")

    await world.faults.kill("gateway", "SIGKILL")
    mkdirSync(orphan, { recursive: true, mode: 0o700 })
    await world.faults.restart("gateway")

    const after = await people.owner.client()
    try {
      const listed = (await after.agentAccounts.list()).accounts
      const mine = listed.filter((row) => row.id === work.id || row.id === home.id)
      assert.equal(mine.length, 2, "the accounts did not survive the kill")
      assert.equal(listed.find((row) => row.id === work.id)?.isDefault, true)
      assert.equal(
        listed.find((row) => row.agent === "codex" && row.id === "default")?.isDefault,
        false,
        "two codex accounts are the default",
      )
      assert.equal(listed.find((row) => row.id === home.id)?.label, "Personal")
    } finally {
      after.close()
    }
    const kept = (await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)).map(
      (row) => row.value.id,
    )
    for (const made of [work, home])
      assert.ok(kept.includes(made.id), `the start sweep deleted ${made.id}'s folder`)
    assert.ok(
      !kept.includes("acct_zzzzzzzzzz"),
      "the start sweep kept a folder with no account",
    )
  },
)
