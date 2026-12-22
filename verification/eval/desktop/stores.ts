import { existsSync, readdirSync, readFileSync, renameSync, writeFileSync } from "node:fs"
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

export const FIRST_CARRIED_METADATA = Math.min(
  ...readdirSync(
    new URL(
      "../../../crates/nessa-conversation/src/infrastructure/store/",
      import.meta.url,
    ),
  ).flatMap((name) => {
    const from = /^metadata_from_(\d+)\.sql$/.exec(name)?.[1]
    return from === undefined ? [] : [Number(from)]
  }),
)

export function rewriteAsFirstCarried(directory: string): string {
  const path = metadataFile(directory)
  const older = `${path}.older`
  writeFileSync(older, "", { mode: 0o600 })
  const database = new DatabaseSync(older)
  try {
    database.exec("PRAGMA foreign_keys = OFF")
    database.exec(
      readFileSync(
        new URL(
          `../../../crates/nessa-conversation/tests/fixtures/metadata_v${FIRST_CARRIED_METADATA}.sql`,
          import.meta.url,
        ),
        "utf8",
      ),
    )
    database.prepare("ATTACH DATABASE ? AS newer").run(path)
    const columns = (schema: string, table: string) =>
      database
        .prepare("SELECT name FROM pragma_table_info(?, ?)")
        .all(table, schema)
        .map((row) => String(row.name))
    const tables = database
      .prepare(
        "SELECT name FROM main.sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
      )
      .all()
      .map((row) => String(row.name))
    for (const table of tables) {
      const newer = columns("newer", table)
      const shared = columns("main", table).filter((name) => newer.includes(name))
      if (shared.length === 0) continue
      database.exec(
        `INSERT OR REPLACE INTO main.${table} (${shared.join(", ")})
         SELECT ${shared.join(", ")} FROM newer.${table}`,
      )
    }
  } finally {
    database.close()
  }
  renameSync(older, path)
  return path
}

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
      .all()
      .map((row) => ({ ...row })) as {
      organization_id: string
      owner_kind: string
      owner_id: string
    }[]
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

export function sessionRecords(directory: string): string {
  return join(metadataFile(directory), "..", "sessions", "records.sqlite3")
}

export function markRecords(path: string): void {
  const database = new DatabaseSync(path)
  try {
    database.exec("CREATE TABLE eval_older_marker (x INTEGER)")
  } finally {
    database.close()
  }
}

export function markedRecords(path: string): boolean {
  if (!existsSync(path)) return false
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    return (
      database
        .prepare("SELECT 1 FROM sqlite_master WHERE name = 'eval_older_marker'")
        .get() !== undefined
    )
  } finally {
    database.close()
  }
}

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

export function channelOf(path: string, conversationId: string): string | undefined {
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    const row = database
      .prepare("SELECT channel FROM channel_conversations WHERE conversation = ?")
      .get(conversationId) as { channel: string } | undefined
    return row?.channel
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

export function issuesFile(directory: string): string {
  return join(metadataFile(directory), "..", "issues.sqlite3")
}

export function issueRows(path: string, title: string): number {
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    const row = database
      .prepare("SELECT count(*) AS n FROM issues WHERE title = ?")
      .get(title) as { n: number }
    return row.n
  } finally {
    database.close()
  }
}
