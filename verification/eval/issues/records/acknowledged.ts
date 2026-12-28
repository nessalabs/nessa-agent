import type { Issue } from "@nessa/client/internal"
import type { CheckContext, RecordSourceFactory } from "../../src/api.ts"

export const ACKNOWLEDGED = "issues.acknowledged"

export type Acknowledged = {
  readonly issueId: string
  readonly number: number
  readonly version: number
  readonly status: string
  readonly parentId: string | null
  readonly reused: readonly number[]
}

const ledgers = new Map<string, Map<string, Acknowledged>>()

function ledger(directory: string): Map<string, Acknowledged> {
  const found = ledgers.get(directory)
  if (found !== undefined) return found
  const made = new Map<string, Acknowledged>()
  ledgers.set(directory, made)
  return made
}

export function acknowledge(context: CheckContext, issue: Issue): void {
  const gateway = context.world.gateway
  if (gateway === undefined) throw new Error("an acknowledged write needs a gateway")
  const rows = ledger(gateway.directory)
  const held = rows.get(issue.issueId)
  if (held !== undefined && held.version >= issue.revision) {
    rows.set(issue.issueId, { ...held, reused: [...held.reused, issue.revision] })
    return
  }
  rows.set(issue.issueId, {
    issueId: issue.issueId,
    number: issue.number,
    version: issue.revision,
    status: issue.status,
    parentId: issue.parentId ?? null,
    reused: held?.reused ?? [],
  })
}

export const acknowledgedRecords: RecordSourceFactory = (gateway) => ({
  records: [ACKNOWLEDGED],
  async rows(record) {
    if (record !== ACKNOWLEDGED) return []
    return [...ledger(gateway.directory).values()].map((value) => ({
      record,
      key: [value.issueId],
      value,
    }))
  },
})
