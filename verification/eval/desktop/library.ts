import { existsSync } from "node:fs"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { namespaceOf } from "./namespace.ts"

export type ListedRow = {
  readonly artifact: string
  readonly name: string
  readonly version: number
  readonly seq: number
}

export function listingFile(directory: string): string {
  return join(namespaceOf(directory), "conversations", "artifact-listing.sqlite3")
}

function read<T>(path: string, query: (database: DatabaseSync) => T, empty: T): T {
  if (!existsSync(path)) return empty
  const database = new DatabaseSync(path, { readOnly: true, timeout: 5000 })
  try {
    return query(database)
  } finally {
    database.close()
  }
}

export function listedRows(path: string, conversationId: string): readonly ListedRow[] {
  return read(
    path,
    (database) =>
      database
        .prepare(
          "SELECT artifact, name, version, seq FROM artifact_listing WHERE conversation = ? ORDER BY seq DESC",
        )
        .all(conversationId)
        .map((row) => ({
          artifact: String(row.artifact),
          name: String(row.name),
          version: Number(row.version),
          seq: Number(row.seq),
        })),
    [],
  )
}

export function owed(path: string, conversationId: string): boolean {
  return read(
    path,
    (database) =>
      database
        .prepare("SELECT 1 AS one FROM artifact_owed WHERE conversation = ?")
        .get(conversationId) !== undefined,
    false,
  )
}
