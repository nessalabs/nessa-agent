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
    const accounts = (await people.owner.app()).calls.agents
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
      id: home.id,
      label: "Personal",
      expectedRevision: home.revision,
    })
    await accounts.setAccountDefault({ agent: "codex", id: work.id })
    const folders = await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)
    const workFolder = folders.find((row) => row.value.id === work.id)
    assert.ok(workFolder, `${work.id} has no folder`)
    const orphan = join(dirname(workFolder.value.path), "acct_zzzzzzzzzz")

    await world.faults.kill("gateway", "SIGKILL")
    mkdirSync(orphan, { recursive: true, mode: 0o700 })
    await world.faults.restart("gateway")

    const after = await people.owner.app()
    const listed = (await after.calls.agents.listAccounts()).accounts
    const mine = listed.filter((row) => row.id === work.id || row.id === home.id)
    assert.equal(mine.length, 2, "the accounts did not survive the kill")
    assert.equal(listed.find((row) => row.id === work.id)?.isDefault, true)
    assert.equal(
      listed.find((row) => row.agent === "codex" && row.id === "default")?.isDefault,
      false,
      "two codex accounts are the default",
    )
    assert.equal(listed.find((row) => row.id === home.id)?.label, "Personal")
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
