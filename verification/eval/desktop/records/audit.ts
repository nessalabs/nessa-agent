import { existsSync, readdirSync, readFileSync } from "node:fs"
import { join } from "node:path"
import type { RecordRow, RecordSourceFactory } from "../../src/api.ts"

export const APPS_AUDIT = "audit.apps"
export const COMPUTE_AUDIT = "audit.compute"
export const SIMULATORS_AUDIT = "audit.simulators"
export const SESSION_JOURNAL = "audit.sessions"
export const WINDOW_CONTROL_AUDIT = "audit.window-control"
export const NAMED_FILE_NUDGE_AUDIT = "audit.named-file-nudges"
export const TURN_ORIGIN_AUDIT = "audit.turn-origins"

export type AuditRecord = Readonly<Record<string, unknown>>

const FOLDERS: Readonly<Record<string, string>> = {
  [APPS_AUDIT]: "apps",
  [COMPUTE_AUDIT]: "compute",
  [SIMULATORS_AUDIT]: "simulators",
  [SESSION_JOURNAL]: "sessions",
  [WINDOW_CONTROL_AUDIT]: "window-control",
  [NAMED_FILE_NUDGE_AUDIT]: "named-file-nudges",
  [TURN_ORIGIN_AUDIT]: "turn-origins",
}

function kept(path: string): string | undefined {
  try {
    return readFileSync(path, "utf8")
  } catch (error) {
    if ((error as { code?: unknown }).code === "ENOENT") return undefined
    throw error
  }
}

function rows(namespace: string, record: string): readonly RecordRow<AuditRecord>[] {
  const folder = join(namespace, "conversations", "audit", FOLDERS[record])
  if (!existsSync(folder)) return []
  return readdirSync(folder)
    .filter((name) => name.endsWith(".json") && !name.startsWith("."))
    .flatMap((name) => {
      const text = kept(join(folder, name))
      return text === undefined
        ? []
        : [{ record, key: [name], value: JSON.parse(text) as AuditRecord }]
    })
}

export const auditRecords: RecordSourceFactory = (gateway) => ({
  records: [
    APPS_AUDIT,
    COMPUTE_AUDIT,
    SIMULATORS_AUDIT,
    SESSION_JOURNAL,
    WINDOW_CONTROL_AUDIT,
    NAMED_FILE_NUDGE_AUDIT,
    TURN_ORIGIN_AUDIT,
  ],
  async rows(record) {
    return Object.hasOwn(FOLDERS, record) ? rows(gateway.namespace, record) : []
  },
})
