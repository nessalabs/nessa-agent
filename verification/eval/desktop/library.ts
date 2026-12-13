import { randomUUID } from "node:crypto"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import type { PersonClient } from "../src/api.ts"
import { namespaceOf } from "./namespace.ts"

export type LibraryRow = Awaited<
  ReturnType<PersonClient["artifacts"]["library"]>
>["rows"][number]

type LibraryParams = Parameters<PersonClient["artifacts"]["library"]>[0]

export type LibraryAsk = Omit<LibraryParams, "sort" | "cursor"> & {
  readonly sort?: LibraryParams["sort"]
}

export async function libraryPage(
  person: PersonClient,
  ask: LibraryAsk = {},
): ReturnType<PersonClient["artifacts"]["library"]> {
  return person.artifacts.library({ ...ask, sort: ask.sort ?? "newest" })
}

export async function libraryRows(
  person: PersonClient,
  ask: LibraryAsk = {},
): Promise<{ readonly rows: readonly LibraryRow[]; readonly whole: boolean }> {
  const rows: LibraryRow[] = []
  let page = await libraryPage(person, ask)
  let whole = page.whole
  rows.push(...page.rows)
  while (page.next) {
    page = await person.artifacts.library({
      ...ask,
      sort: ask.sort ?? "newest",
      cursor: page.next,
    })
    whole &&= page.whole
    rows.push(...page.rows)
  }
  return { rows, whole }
}

export async function chatRows(
  person: PersonClient,
  conversationId: string,
): Promise<{ readonly rows: readonly LibraryRow[]; readonly whole: boolean }> {
  const { rows, whole } = await libraryRows(person)
  return { rows: rows.filter((row) => row.conversationId === conversationId), whole }
}

export function listingFile(directory: string): string {
  return join(namespaceOf(directory), "conversations", "artifact-listing.sqlite3")
}

export function plantUnreadableChats(path: string, count: number): void {
  const database = new DatabaseSync(path, { timeout: 5000 })
  try {
    database.exec("BEGIN IMMEDIATE")
    const last = Number(
      (
        database.prepare("SELECT last_seq FROM listing_identity").get() as {
          last_seq: number
        }
      ).last_seq,
    )
    const insert = database.prepare(
      "INSERT INTO artifact_listing (conversation, artifact, name, name_folded, media_type, " +
        "size, version, digest, recorded_at_ms, actor_kind, turn, seq, recent_ms) " +
        "VALUES (?, ?, 'theirs.md', 'theirs.md', 'text/markdown', 3, 1, ?, 7, 'agent', NULL, ?, 7)",
    )
    for (let index = 0; index < count; index += 1) {
      insert.run(
        randomUUID(),
        index.toString(16).padStart(32, "0"),
        `sha256:${"b".repeat(64)}`,
        last + 1 + index,
      )
    }
    database.prepare("UPDATE listing_identity SET last_seq = ?").run(last + count)
    database.exec("COMMIT")
  } finally {
    database.close()
  }
}
