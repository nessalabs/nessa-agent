import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import { mkdirSync } from "node:fs"
import { dirname, join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { gateway, mock, story } from "../../src/index.ts"
import {
  ACCOUNT_FOLDERS,
  agentAccounts,
  type AccountFolder,
} from "../records/agent-accounts.ts"

const RETIRED = "retired-agent"
const RETIRED_ACCOUNT = "acct_rrrrrrrrrr"

function accountsStore(namespace: string): string {
  return join(namespace, "auth", "agent-accounts", "agent-accounts.sqlite3")
}

function plantRetiredRow(namespace: string, from: string): void {
  const database = new DatabaseSync(accountsStore(namespace), { timeout: 5_000 })
  try {
    const columns = database
      .prepare("SELECT name FROM pragma_table_info('agent_accounts')")
      .all()
      .map((row) => String(row.name))
    const chosen = columns.map((column) =>
      column === "agent" ? "?" : column === "id" ? "?" : column,
    )
    database
      .prepare(
        `INSERT INTO agent_accounts (${columns.join(", ")}) SELECT ${chosen.join(", ")} FROM agent_accounts WHERE id = ?`,
      )
      .run(
        ...columns.flatMap((column) =>
          column === "agent" ? [RETIRED] : column === "id" ? [RETIRED_ACCOUNT] : [],
        ),
        from,
      )
  } finally {
    database.close()
  }
}

function retiredRows(namespace: string): number {
  const database = new DatabaseSync(accountsStore(namespace), {
    readOnly: true,
    timeout: 5_000,
  })
  try {
    const row = database
      .prepare("SELECT COUNT(*) AS count FROM agent_accounts WHERE agent = ?")
      .get(RETIRED)
    return Number(row?.count ?? 0)
  } finally {
    database.close()
  }
}

export default story(
  {
    rule: "AGENT-034",
    scenario: "registry-restart-with-retired-agent",
    needs: ["world.local", "records.read", "fault.kill"],
    world: {
      gateway: gateway.local(),
      agents: { codex: mock.codex() },
      records: [agentAccounts],
    },
  },
  async ({ world, people }) => {
    const namespace = world.gateway?.namespace
    assert.ok(namespace, "the world has no local gateway")
    const accounts = (await people.owner.app()).agents
    const work = await accounts.addAccount(
      { agent: "codex", label: "Work", kind: "folder" },
      { requestId: randomUUID() },
    )
    const folders = await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)
    const workFolder = folders.find((row) => row.value.id === work.accountId)
    assert.ok(workFolder, `${work.accountId} has no folder`)
    const retiredFolder = join(
      dirname(dirname(workFolder.value.path)),
      RETIRED,
      RETIRED_ACCOUNT,
    )

    await world.faults.kill("gateway", "SIGKILL")
    plantRetiredRow(namespace, work.accountId)
    mkdirSync(retiredFolder, { recursive: true, mode: 0o700 })
    await world.faults.restart("gateway")

    const after = await people.owner.app()
    const listed = (await after.agents.listAccounts()).items
    assert.ok(
      listed.some((row) => row.accountId === work.accountId),
      "the listed agent's account did not survive the restart",
    )
    assert.ok(
      listed.every((row) => row.agent !== RETIRED),
      "an account of an agent no snapshot lists was offered",
    )
    const described = await after.agents.listDetails()
    assert.ok(
      described.items.every((agent) => agent.name !== RETIRED),
      "agents.listDetails listed an agent the catalog does not",
    )
    assert.equal(retiredRows(namespace), 1, "the start dropped the retired agent's row")
    const kept = (await world.records.read<AccountFolder>(ACCOUNT_FOLDERS)).map(
      (row) => `${row.value.agent}/${row.value.id}`,
    )
    assert.ok(
      kept.includes(`${RETIRED}/${RETIRED_ACCOUNT}`),
      "the start sweep deleted the retired agent's folder",
    )
  },
)
