/**
 * Turns a stopped gateway's conversation metadata back into the file an
 * older build wrote, so the next start has to bring it forward
 * (`conversation-stress.mjs`, step `upgrade`). Only what the file can lose
 * without losing anything is taken back:
 *
 *   version 6   the build before resumable turns: no `unfinished_turns`
 *               and no `model_requests`, when both are empty
 *   version 7   the build before model changes: no `model_requests`, when
 *               only that is empty
 *   version 7   the build that added `model_requests` without raising the
 *               version, when it holds rows
 *
 *   version 9   the build before closed threads were kept: no
 *               `closed_threads`, when it is empty and a switch is kept
 *   version 10  the build before agents could ask their owner: no
 *               `summaries.ask`, when a closed thread is kept
 *   version 11  the build before decisions were kept: no `owner_decisions`
 *               and no `decision_settings`, when an ask waits in
 *               `summaries.ask` (the newer build brings it in again)
 *
 *   version 12  the build before app namespaces: no `app_namespace` column
 *               or owner/namespace index, when all conversations are built-in
 *               but a decision or decision setting must be kept
 *   version 13  the build before token usage was kept: no `token_usage`,
 *               when it is empty but a non-built-in namespace is kept
 *   version 14  rows in `token_usage` stay as they are: an older build
 *               could not keep them
 *
 * Versions before 14 need `token_usage` empty, versions before 13 every
 * conversation built-in, and versions before 12 need `owner_decisions` and `decision_settings` empty.
 * Versions before 11 also need no ask waiting in `summaries.ask`,
 * those before 10 `closed_threads` empty, which version 10 added, and those
 * before 9 `agent_switches` empty, which version 9 added.
 *
 * The gateway must be stopped: this writes the file it holds.
 */
import {
  existsSync,
  mkdirSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { join, sep } from "node:path"
import { DatabaseSync } from "node:sqlite"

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

/** The file's `user_version`. */
export function schemaVersion(path) {
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    return database.prepare("PRAGMA user_version").get().user_version
  } finally {
    database.close()
  }
}

/** Rewrites `path` as the oldest build it can be without losing a row; returns that version. */
export function asOlderBuild(path) {
  const database = new DatabaseSync(path)
  try {
    database.exec("BEGIN IMMEDIATE")
    const original = database.prepare("PRAGMA user_version").get().user_version
    if (original !== 14)
      throw new Error(`expected a version 14 metadata file, found ${original}`)
    const finish = (version) => {
      database.exec(`PRAGMA user_version = ${version}`)
      database.exec("COMMIT")
      return version
    }
    const rows = (table) => database.prepare(`SELECT count(*) AS n FROM ${table}`).get().n
    // Reverse each upgrade only when older builds can represent every row.
    if (rows("token_usage") > 0) {
      database.exec("ROLLBACK")
      return original
    }
    database.exec("DROP INDEX token_usage_by_owner")
    database.exec("DROP TABLE token_usage")
    if (rows("conversations WHERE app_namespace <> 'nessa'") > 0) return finish(13)
    database.exec("DROP INDEX conversations_by_owner_namespace")
    database.exec("ALTER TABLE conversations DROP COLUMN app_namespace")
    if (rows("owner_decisions") + rows("decision_settings") > 0) return finish(12)
    const closed = rows("closed_threads")
    const switches = rows("agent_switches")
    database.exec("DROP TABLE owner_decisions")
    database.exec("DROP TABLE decision_settings")
    if (rows("summaries WHERE ask IS NOT NULL") > 0) return finish(11)
    database.exec("ALTER TABLE summaries DROP COLUMN ask")
    if (closed > 0) return finish(10)
    database.exec("DROP TABLE closed_threads")
    if (switches > 0) return finish(9)
    const models = rows("model_requests")
    const turns = rows("unfinished_turns")
    database.exec("DROP TABLE agent_switches")
    if (models === 0) database.exec("DROP TABLE model_requests")
    if (models === 0 && turns === 0) database.exec("DROP TABLE unfinished_turns")
    return finish(models === 0 && turns === 0 ? 6 : 7)
  } finally {
    database.close()
  }
}

/** A JSON file the gateway reads, private as it writes them. */
function writePrivate(directory, name, value) {
  mkdirSync(directory, { recursive: true, mode: 0o700 })
  writeFileSync(join(directory, name), `${JSON.stringify(value)}\n`, { mode: 0o600 })
}

/**
 * Write the place record an older build kept for conversation `id`, which
 * ran here: `places/<id>.json` `{schemaVersion, placed: "here"}`. This build
 * writes none, and must still read it as here.
 */
export function asOlderHere(conversations, id) {
  writePrivate(join(conversations, "places"), `${id}.json`, {
    schemaVersion: 1,
    placed: "here",
  })
}

/**
 * Where conversation `id` runs, as the gateway keeps it under its
 * `conversations` directory: `places/<id>.json`, else an older build's
 * `placements/<id>.json` and, for the pool, `bindings/<id>.json`. `null`
 * when none is kept, which is here.
 */
export function placeOf(conversations, id) {
  const read = (directory) => {
    const path = join(conversations, directory, `${id}.json`)
    return existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : null
  }
  const record = read("places")
  if (record)
    return { placed: record.placed, worker: record.worker, context: record.context }
  const placement = read("placements")
  if (!placement) return null
  const binding = placement.host === "peer:any" ? read("bindings") : null
  return { placed: placement.host, worker: binding?.worker, context: binding?.context }
}

/**
 * Turn the place records under a stopped gateway's `conversations`
 * directory back into the files an older build kept (all of them, or the
 * one of `only`): here as no file at all, anywhere else as
 * `placements/<id>.json` `{schemaVersion, host}`, and a pool conversation's
 * worker as `bindings/<id>.json` `{schemaVersion, worker, context}`. The
 * place records are removed, so the gateway must read the older files.
 * Answers the ids it turned back.
 */
export function asEarlierPlaces(conversations, only) {
  const places = join(conversations, "places")
  if (!existsSync(places)) return []
  const ids = readdirSync(places)
    .filter((name) => name.endsWith(".json"))
    .map((name) => name.slice(0, -".json".length))
    .filter((id) => only === undefined || id === only)
  for (const id of ids) {
    const record = JSON.parse(readFileSync(join(places, `${id}.json`), "utf8"))
    // Each older file says what the record does, or is gone: no placement
    // for here, no binding before a worker holds it.
    if (record.placed !== "here")
      writePrivate(join(conversations, "placements"), `${id}.json`, {
        schemaVersion: 1,
        host: record.placed,
      })
    else rmSync(join(conversations, "placements", `${id}.json`), { force: true })
    if (record.worker)
      writePrivate(join(conversations, "bindings"), `${id}.json`, {
        schemaVersion: 1,
        worker: record.worker,
        ...(record.context ? { context: record.context } : {}),
      })
    else rmSync(join(conversations, "bindings", `${id}.json`), { force: true })
    rmSync(join(places, `${id}.json`))
  }
  return ids
}
