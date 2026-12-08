import { existsSync, readdirSync, statSync } from "node:fs"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import type { GatewayEndpoint, RecordRow, RecordSource } from "../../src/api.ts"

export const ACCOUNT_FOLDERS = "agentAccount.folders"
export const ACCOUNT_PROCESSES = "agentAccount.processes"

export type AccountFolder = {
  readonly agent: string
  readonly id: string
  readonly path: string
  readonly mode: number
}

export type AccountProcess = {
  readonly sequence: number
  readonly run: string
  readonly group: number | null
  readonly purpose: string
}

const store = (namespace: string) => join(namespace, "auth")

const directories = (path: string) =>
  existsSync(path)
    ? readdirSync(path, { withFileTypes: true }).filter((entry) => entry.isDirectory())
    : []

function folders(namespace: string): readonly RecordRow<AccountFolder>[] {
  const root = join(store(namespace), "accounts")
  return directories(root).flatMap((agent) =>
    directories(join(root, agent.name)).flatMap((account) => {
      const path = join(root, agent.name, account.name)
      const found = statSync(path, { throwIfNoEntry: false })
      if (found === undefined) return []
      const mode = found.mode & 0o777
      return {
        record: ACCOUNT_FOLDERS,
        key: [agent.name, account.name],
        value: {
          agent: agent.name,
          id: account.name,
          path,
          mode,
        },
      }
    }),
  )
}

function processes(namespace: string): readonly RecordRow<AccountProcess>[] {
  const path = join(store(namespace), "agent-accounts", "agent-accounts.sqlite3")
  if (!existsSync(path)) return []
  const database = new DatabaseSync(path, { readOnly: true, timeout: 5_000 })
  try {
    return database
      .prepare(
        "SELECT sequence, gateway_run AS run, process_group AS grp, purpose FROM agent_account_processes ORDER BY sequence",
      )
      .all()
      .map((row) => ({
        record: ACCOUNT_PROCESSES,
        key: [Number(row.sequence)],
        value: {
          sequence: Number(row.sequence),
          run: String(row.run),
          group: row.grp === null ? null : Number(row.grp),
          purpose: String(row.purpose),
        },
      }))
  } finally {
    database.close()
  }
}

export const agentAccounts = (gateway: GatewayEndpoint): RecordSource => ({
  records: [ACCOUNT_FOLDERS, ACCOUNT_PROCESSES],
  rows: async (record) =>
    record === ACCOUNT_FOLDERS
      ? folders(gateway.namespace)
      : processes(gateway.namespace),
})
