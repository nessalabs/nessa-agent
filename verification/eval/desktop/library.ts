import { randomUUID } from "node:crypto"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import type { PersonClient } from "../src/api.ts"
import { namespaceOf } from "./namespace.ts"

export type LibraryRow = Awaited<
  ReturnType<PersonClient["artifacts"]["list"]>
>["items"][number]

type LibraryParams = Parameters<PersonClient["artifacts"]["list"]>[0]

export type LibraryAsk = Omit<LibraryParams, "sort" | "cursor"> & {
  readonly sort?: LibraryParams["sort"]
}

export async function libraryPage(
  person: PersonClient,
  ask: LibraryAsk = {},
): ReturnType<PersonClient["artifacts"]["list"]> {
  return person.artifacts.list({ ...ask, sort: ask.sort ?? "newest" })
}

export async function libraryRows(
  person: PersonClient,
  ask: LibraryAsk = {},
): Promise<{ readonly rows: readonly LibraryRow[]; readonly whole: boolean }> {
  const rows: LibraryRow[] = []
  let page = await libraryPage(person, ask)
  let whole = page.whole
  rows.push(...page.items)
  while (page.next) {
    page = await person.artifacts.list({
      ...ask,
      sort: ask.sort ?? "newest",
      after: page.next,
    })
    whole &&= page.whole
    rows.push(...page.items)
  }
  return { rows, whole }
}

export async function chatRows(
  person: PersonClient,
  conversationId: string,
): Promise<{ readonly rows: readonly LibraryRow[]; readonly whole: boolean }> {
  const { rows, whole } = await libraryRows(person)
  return { rows: rows.filter((row) => row.sessionId === conversationId), whole }
}

export function artifactStoreFile(directory: string): string {
  return join(namespaceOf(directory), "auth", "artifacts.sqlite3")
}

export function plantUnreadableChats(path: string, count: number): void {
  const database = new DatabaseSync(path, { timeout: 5000 })
  try {
    database.exec("BEGIN IMMEDIATE")
    const { last } = database
      .prepare("SELECT max(position) AS last FROM audit")
      .get() as { last: number }
    const { organization } = database
      .prepare("SELECT organization FROM artifacts LIMIT 1")
      .get() as { organization: string }
    const artifact = database.prepare(
      "INSERT INTO artifacts (id, organization, owner_kind, owner, app, name, name_folded, renamed, " +
        "made_in, created_at, change, newest, held, seq, recent_at) " +
        "VALUES (?, ?, 'person', 'theirs', 'nessa', 'theirs.md', 'theirs.md', 0, ?, 7, 1, 1, 3, ?, 7)",
    )
    const version = database.prepare(
      "INSERT INTO versions (artifact, number, blob, digest, media_type, size, source, recorded_at) " +
        "VALUES (?, 1, ?, ?, 'text/markdown', 3, 'person', 7)",
    )
    const link = database.prepare(
      "INSERT INTO links (conversation, artifact, name, linked_at) VALUES (?, ?, 'theirs.md', 7)",
    )
    const audit = database.prepare(
      "INSERT INTO audit (position, artifact, change, action, conversation, chat_deleted, " +
        "principal, surface, request, at) VALUES (?, ?, 1, 'created', ?, 0, 'theirs', 'planted', 'planted', 7)",
    )
    for (let index = 0; index < count; index += 1) {
      const id = index.toString(16).padStart(32, "0")
      const chat = randomUUID()
      const position = last + 1 + index
      artifact.run(id, organization, chat, position)
      version.run(id, randomUUID(), `sha256:${"b".repeat(64)}`)
      link.run(chat, id)
      audit.run(position, id, chat)
    }
    database.exec("COMMIT")
  } finally {
    database.close()
  }
}
