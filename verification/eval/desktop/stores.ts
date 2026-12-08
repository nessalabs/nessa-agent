import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import type { NessaClient } from "@nessa/client"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { metadataFile } from "./namespace.ts"

export const CURRENT_METADATA = Number(
  /PRAGMA user_version = (\d+);\s*$/.exec(
    readFileSync(
      new URL(
        "../../../crates/nessa-conversation/src/infrastructure/schema.sql",
        import.meta.url,
      ),
      "utf8",
    ),
  )?.[1],
)

export function schemaVersion(path: string): number {
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    return Number(
      (database.prepare("PRAGMA user_version").get() as { user_version: number })
        .user_version,
    )
  } finally {
    database.close()
  }
}

export function conversationRows(path: string): number {
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    return Number(
      (database.prepare("SELECT count(*) AS n FROM conversations").get() as { n: number })
        .n,
    )
  } finally {
    database.close()
  }
}

export function ownerRows(
  path: string,
  table: "conversations" | "channels",
): readonly { organization_id: string; owner_kind: string; owner_id: string }[] {
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    return database
      .prepare(`SELECT DISTINCT organization_id, owner_kind, owner_id FROM ${table}`)
      .all() as { organization_id: string; owner_kind: string; owner_id: string }[]
  } finally {
    database.close()
  }
}

export function writeAtVersion(
  directory: string,
  owner: string,
  version: number,
): string {
  const path = metadataFile(directory)
  const database = new DatabaseSync(path)
  try {
    database.exec(`INSERT INTO catalogue_owners VALUES ('org', 'person', '${owner}', 1);
      INSERT INTO conversations (id, organization_id, owner_kind, owner_id,
        creator_surface, creation_action, creation_requested_at_ms, agent, model,
        approval_mode, creation_revision, change_revision, creator_id,
        creation_owner_kind, creation_owner_id)
      VALUES ('${owner}-chat', 'org', 'person', '${owner}', 'panel', 'create', 1,
        'claude', 'm', 'ask', 1, 1, '${owner}', 'person', '${owner}');
      PRAGMA user_version = ${version};`)
  } finally {
    database.close()
  }
  return path
}

export function sessionRecord(directory: string): string {
  const sessions = join(metadataFile(directory), "..", "sessions")
  mkdirSync(sessions, { recursive: true, mode: 0o700 })
  const record = join(sessions, "older-session")
  writeFileSync(record, "older\n", { mode: 0o600 })
  return record
}

export const exists = existsSync

export function channelsFile(directory: string): string {
  return join(metadataFile(directory), "..", "channels.sqlite3")
}

export function channelRows(path: string, requestId: string): number {
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    const row = database
      .prepare("SELECT count(*) AS n FROM channels WHERE request_id = ?")
      .get(requestId) as { n: number }
    return row.n
  } finally {
    database.close()
  }
}

export function leftInFolder(directory: string, name: string): string {
  const path = join(metadataFile(directory), "..", name)
  writeFileSync(path, "older\n", { mode: 0o600 })
  return path
}

export async function makeChannel(
  client: NessaClient,
  requestId: string,
): Promise<string> {
  const made = await client.channels.create({
    requestId,
    name: `Channel ${requestId.slice(0, 8)}`,
    agent: "codex",
    model: "gpt-6-astra",
    coordinator: false,
  })
  return made.channelId
}
