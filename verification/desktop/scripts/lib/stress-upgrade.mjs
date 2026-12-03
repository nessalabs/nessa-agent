/**
 * Turns the place records under a stopped gateway's `conversations`
 * directory back into the files an older build kept, so the next start has
 * to read them (`conversation-stress.mjs`, step `upgrade`). Conversation
 * metadata has no upgrade: an older file starts the folder again
 * (`stress-steps/storeReset.mjs`).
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
