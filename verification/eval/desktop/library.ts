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

/** The Library listing's own file in the gateway's conversations folder. */
export function listingFile(directory: string): string {
  return join(namespaceOf(directory), "conversations", "artifact-listing.sqlite3")
}

function read<T>(path: string, query: (database: DatabaseSync) => T, empty: T): T {
  if (!existsSync(path)) return empty
  // The gateway holds the file locked while it commits; wait that out
  // rather than throw out of a waitFor poll.
  const database = new DatabaseSync(path, { readOnly: true, timeout: 5000 })
  try {
    return query(database)
  } finally {
    database.close()
  }
}

/** One chat's listing rows, newest first. */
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

/** Whether the listing owes this chat a drain. */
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
