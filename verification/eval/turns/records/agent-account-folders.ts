import { existsSync, readdirSync, statSync } from "node:fs"
import { join } from "node:path"
import type { GatewayEndpoint, RecordRow, RecordSource } from "../../src/api.ts"

export const ACCOUNT_FOLDERS = "agentAccount.folders"

export type AccountFolder = {
  readonly agent: string
  readonly id: string
  readonly path: string
  readonly mode: number
}

function accountsRoot(directory: string): string | undefined {
  const pending = [directory]
  while (pending.length > 0) {
    const next = pending.pop() as string
    let entries
    try {
      entries = readdirSync(next, { withFileTypes: true })
    } catch {
      continue
    }
    for (const entry of entries) {
      if (!entry.isDirectory()) continue
      const path = join(next, entry.name)
      if (entry.name === "accounts" && existsSync(join(next, "agent-accounts")))
        return path
      pending.push(path)
    }
  }
  return undefined
}

function folders(directory: string): readonly RecordRow<AccountFolder>[] {
  const root = accountsRoot(directory)
  if (root === undefined) return []
  return readdirSync(root, { withFileTypes: true })
    .filter((agent) => agent.isDirectory())
    .flatMap((agent) =>
      readdirSync(join(root, agent.name), { withFileTypes: true })
        .filter((account) => account.isDirectory())
        .map((account) => {
          const path = join(root, agent.name, account.name)
          return {
            record: ACCOUNT_FOLDERS,
            key: [agent.name, account.name],
            value: {
              agent: agent.name,
              id: account.name,
              path,
              mode: statSync(path).mode & 0o777,
            },
          }
        }),
    )
}

export const accountFolders = (gateway: GatewayEndpoint): RecordSource => ({
  records: [ACCOUNT_FOLDERS],
  rows: async () => folders(gateway.directory),
})

export const ACCOUNT_AGENTS = {
  claude: { kind: "claude", native: false },
  codex: { kind: "codex", native: false },
} as const
