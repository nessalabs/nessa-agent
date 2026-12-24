import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { mkdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { gateway, mock, story } from "../../src/index.ts"
import {
  ACCOUNT_FOLDERS,
  agentAccounts,
  type AccountFolder,
} from "../records/agent-accounts.ts"

export default story(
  {
    rule: "AACCT-002",
    scenario: "accounts-survive-a-gateway-kill",
    needs: ["world.local", "records.read", "fault.kill"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [agentAccounts],
    },
  },
  async ({ world, people }) => {
    const accounts = (await people.owner.app()).agents
    const work = await accounts.addAccount(
      { agent: "codex", label: "Work", kind: "folder" },
      { requestId: randomUUID() },
    )
    const home = await accounts.addAccount(
      { agent: "codex", label: "Home", kind: "folder" },
      { requestId: randomUUID() },
    )
    await accounts.renameAccount({
      agent: "codex",
      accountId: home.accountId,
      label: "Personal",
      ifRevision: home.revision,
    })
    await accounts.setAccountDefault({ agent: "codex", accountId: work.accountId })
    const folders = await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)
    const workFolder = folders.find((row) => row.value.id === work.accountId)
    assert.ok(workFolder, `${work.accountId} has no folder`)
    const orphan = join(dirname(workFolder.value.path), "acct_zzzzzzzzzz")

    await world.faults.kill("gateway", "SIGKILL")
    mkdirSync(orphan, { recursive: true, mode: 0o700 })
    await world.faults.restart("gateway")

    const after = await people.owner.app()
    const listed = (await after.agents.listAccounts()).items
    const mine = listed.filter(
      (row) => row.accountId === work.accountId || row.accountId === home.accountId,
    )
    assert.equal(mine.length, 2, "the accounts did not survive the kill")
    assert.equal(listed.find((row) => row.accountId === work.accountId)?.isDefault, true)
    assert.equal(
      listed.find((row) => row.agent === "codex" && row.accountId === "default")
        ?.isDefault,
      false,
      "two codex accounts are the default",
    )
    assert.equal(
      listed.find((row) => row.accountId === home.accountId)?.label,
      "Personal",
    )
    const kept = (await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)).map(
      (row) => row.value.id,
    )
    for (const made of [work, home])
      assert.ok(
        kept.includes(made.accountId),
        `the start sweep deleted ${made.accountId}'s folder`,
      )
    assert.ok(
      !kept.includes("acct_zzzzzzzzzz"),
      "the start sweep kept a folder with no account",
    )
  },
)
