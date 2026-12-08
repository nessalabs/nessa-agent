/**
 * Finds the conversation metadata file under a gateway's data directory, for
 * the stress step `groupStoreOffline`. The older place records it once
 * wrote are now made by eval/desktop/places.ts (PLACE-001).
 */
import { readdirSync } from "node:fs"
import { join, sep } from "node:path"

/** The conversation metadata file under a gateway's data directory. */
export function metadataFile(directory) {
  const found = readdirSync(directory, { recursive: true }).filter(
    (each) =>
      String(each).split(sep).slice(-2).join("/") === "conversations/metadata.sqlite3",
  )
  if (found.length !== 1)
    throw new Error(`expected one conversation metadata file, found ${found.length}`)
  return join(directory, String(found[0]))
}
