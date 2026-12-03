import { strict as assert } from "node:assert"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { DatabaseSync } from "node:sqlite"
import { test } from "node:test"

import {
  asEarlierPlaces,
  asOlderBuild,
  asOlderHere,
  metadataFile,
  placeOf,
  schemaVersion,
} from "./stress-upgrade.mjs"

const definition = readFileSync(
  new URL(
    "../../../../crates/nessa-conversation/src/infrastructure/schema.sql",
    import.meta.url,
  ),
  "utf8",
)

/** A current metadata file, as the gateway creates it, under a data directory. */
function current(fill = "") {
  const directory = mkdtempSync(join(tmpdir(), "stress-upgrade-"))
  const conversations = join(directory, "ci", "instances", "x", "conversations")
  mkdirSync(conversations, { recursive: true })
  const path = join(conversations, "metadata.sqlite3")
  const database = new DatabaseSync(path)
  database.exec(definition)
  database.exec(`INSERT INTO catalogue_owners VALUES ('org', 'alice', 1);
    INSERT INTO conversations (id, organization, owner, creator_surface, creation_action,
      creation_requested_at_ms, agent, model, approval_mode, creation_revision, change_revision)
      VALUES ('c1', 'org', 'alice', 'panel', 'create', 1, 'claude', 'm', 'ask', 1, 1);
    ${fill}`)
  database.close()
  return { directory, path }
}

const askColumn = (path) => {
  const database = new DatabaseSync(path, { readOnly: true })
  const has = database
    .prepare("SELECT name FROM pragma_table_info('summaries')")
    .all()
    .some((row) => row.name === "ask")
  database.close()
  return has
}

const tables = (path) => {
  const database = new DatabaseSync(path, { readOnly: true })
  const names = database
    .prepare("SELECT name FROM sqlite_schema WHERE type = 'table'")
    .all()
    .map((row) => row.name)
  database.close()
  return names
}

function namespaceShape(path) {
  const database = new DatabaseSync(path, { readOnly: true })
  try {
    return {
      column:
        database
          .prepare(
            "SELECT 1 FROM pragma_table_info('conversations') WHERE name = 'app_namespace'",
          )
          .get() !== undefined,
      index:
        database
          .prepare(
            "SELECT 1 FROM pragma_index_list('conversations') WHERE name = 'conversations_by_owner_namespace'",
          )
          .get() !== undefined,
    }
  } finally {
    database.close()
  }
}

function asLegacy(path) {
  const version = asOlderBuild(path)
  assert.deepEqual(namespaceShape(path), { column: false, index: false })
  return version
}

test("a file with nothing in the newer tables goes back to version 6", (t) => {
  const { directory, path } = current()
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  assert.equal(metadataFile(directory), path)
  assert.equal(schemaVersion(path), 14)
  assert.equal(asLegacy(path), 6)
  assert.ok(!tables(path).includes("token_usage"))
  assert.equal(schemaVersion(path), 6)
  assert.ok(!askColumn(path))
  assert.ok(!tables(path).includes("closed_threads"))
  assert.ok(!tables(path).includes("agent_switches"))
  assert.ok(!tables(path).includes("unfinished_turns"))
  assert.ok(!tables(path).includes("model_requests"))
  assert.ok(!tables(path).includes("owner_decisions"))
  assert.ok(!tables(path).includes("decision_settings"))
  assert.ok(tables(path).includes("conversations"))
})

test("a marked turn keeps its table, at version 7", (t) => {
  const { directory, path } = current(
    "INSERT INTO unfinished_turns (conversation_id) VALUES ('c1');",
  )
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  assert.equal(asLegacy(path), 7)
  assert.ok(tables(path).includes("unfinished_turns"))
  assert.ok(!tables(path).includes("model_requests"))
})

test("a model request keeps every table, at version 7", (t) => {
  const { directory, path } =
    current(`INSERT INTO model_requests (conversation_id, request_id,
      initiator, surface, prior_provider, prior_context, requested_provider, requested_context,
      prior_model, prior_mode, requested_model, state, requested_at_ms)
    VALUES ('c1', 'r1', 'alice', 'panel', 'p', 'c', 'p', 'c', 'm', 'ask', 'n', 'pending', 1);`)
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  assert.equal(asLegacy(path), 7)
  assert.ok(tables(path).includes("unfinished_turns"))
  assert.ok(tables(path).includes("model_requests"))
})

test("a file with an agent switch goes back to version 9", (t) => {
  const { directory, path } =
    current(`INSERT INTO agent_switches VALUES ('c1', 'r1', 'alice',
    'panel', 'claude', 'm', 'codex', 'n', 'applied', 1);`)
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  assert.equal(asLegacy(path), 9)
  assert.equal(schemaVersion(path), 9)
  assert.ok(tables(path).includes("agent_switches"))
  assert.ok(!tables(path).includes("closed_threads"))
})

test("a file with a closed thread goes back to version 10", (t) => {
  const { directory, path } = current(
    "INSERT INTO closed_threads (conversation_id) VALUES ('c1');",
  )
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  assert.equal(asLegacy(path), 10)
  assert.equal(schemaVersion(path), 10)
  assert.ok(tables(path).includes("closed_threads"))
  assert.ok(!askColumn(path))
})

test("a file with a waiting ask and no decisions goes back to version 11", (t) => {
  const { directory, path } = current(
    `INSERT INTO summaries (conversation_id, updated_at_ms, archived, ask)
      VALUES ('c1', 1, 0, '{"askId":"a"}');`,
  )
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  assert.equal(asLegacy(path), 11)
  assert.equal(schemaVersion(path), 11)
  assert.ok(askColumn(path))
  assert.ok(!tables(path).includes("owner_decisions"))
  assert.ok(!tables(path).includes("decision_settings"))
  assert.ok(tables(path).includes("closed_threads"))
})

for (const [kept, table, fill] of [
  [
    "a decision",
    "owner_decisions",
    `INSERT INTO owner_decisions (conversation_id, ask_id, asked_at_ms, ask)
      VALUES ('c1', 'a', 1, '{"askId":"a"}');`,
  ],
  [
    "decision settings",
    "decision_settings",
    `INSERT INTO decision_settings VALUES ('org', 'alice', 0, 600);`,
  ],
])
  test(`a built-in file with ${kept} keeps that row at version 12`, (t) => {
    const { directory, path } = current(fill)
    t.after(() => rmSync(directory, { recursive: true, force: true }))
    assert.equal(asLegacy(path), 12)
    assert.equal(schemaVersion(path), 12)
    assert.ok(tables(path).includes("owner_decisions"))
    assert.ok(tables(path).includes("decision_settings"))
    const database = new DatabaseSync(path, { readOnly: true })
    try {
      assert.equal(
        database.prepare(`SELECT count(*) AS rows FROM ${table}`).get().rows,
        1,
      )
    } finally {
      database.close()
    }
  })

test("version 12 goes forward with the built-in namespace and index again", (t) => {
  const { directory, path } = current(
    "INSERT INTO decision_settings VALUES ('org', 'alice', 0, 600);",
  )
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  assert.equal(asLegacy(path), 12)

  const migration = readFileSync(
    new URL(
      "../../../../crates/nessa-conversation/src/infrastructure/schema_upgrades/12.sql",
      import.meta.url,
    ),
    "utf8",
  )
  const database = new DatabaseSync(path)
  try {
    database.exec(migration)
    assert.equal(
      database.prepare("SELECT app_namespace FROM conversations WHERE id = 'c1'").get()
        .app_namespace,
      "nessa",
    )
    assert.equal(
      database.prepare("SELECT count(*) AS rows FROM decision_settings").get().rows,
      1,
    )
  } finally {
    database.close()
  }
  assert.equal(schemaVersion(path), 13)
  assert.deepEqual(namespaceShape(path), { column: true, index: true })
})

test("a non-built-in namespace keeps its column at version 13", (t) => {
  const { directory, path } = current(
    "UPDATE conversations SET app_namespace = 'sample-extension';",
  )
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  assert.equal(asOlderBuild(path), 13)
  assert.equal(schemaVersion(path), 13)
  assert.deepEqual(namespaceShape(path), { column: true, index: true })
  assert.ok(!tables(path).includes("token_usage"))
})

test("version 13 goes forward with an empty token usage table again", (t) => {
  const { directory, path } = current(
    "UPDATE conversations SET app_namespace = 'sample-extension';",
  )
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  assert.equal(asOlderBuild(path), 13)
  const database = new DatabaseSync(path)
  try {
    database.exec(
      readFileSync(
        new URL(
          "../../../../crates/nessa-conversation/src/infrastructure/schema_upgrades/13.sql",
          import.meta.url,
        ),
        "utf8",
      ),
    )
  } finally {
    database.close()
  }
  assert.equal(schemaVersion(path), 14)
  assert.ok(tables(path).includes("token_usage"))
})

test("a token usage row keeps the whole version 14 file unchanged", (t) => {
  const { directory, path } = current(
    `INSERT INTO token_usage VALUES ('org', 'person', 'alice', 'c1', 'e1', 1, 10, 2, NULL, NULL, 5);`,
  )
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  const before = readFileSync(path)
  assert.equal(asOlderBuild(path), 14)
  assert.equal(schemaVersion(path), 14)
  assert.deepEqual(readFileSync(path), before)
})

test("a schema this downgrade does not know is left unchanged", (t) => {
  const { directory, path } = current("PRAGMA user_version = 15;")
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  const before = readFileSync(path)
  assert.throws(() => asOlderBuild(path), /expected a version 14 metadata file, found 15/)
  assert.deepEqual(readFileSync(path), before)
})

test("place records turn back into an older build's placement and binding files", () => {
  const conversations = mkdtempSync(join(tmpdir(), "stress-places-"))
  try {
    const worker = `peer:${"01".repeat(32)}`
    mkdirSync(join(conversations, "places"))
    const put = (id, record) =>
      writeFileSync(
        join(conversations, "places", `${id}.json`),
        `${JSON.stringify({ schemaVersion: 1, ...record })}\n`,
      )
    put("here", { placed: "here" })
    put("host", { placed: "devbox" })
    // Older files the record no longer agrees with are not left to be read.
    mkdirSync(join(conversations, "placements"), { recursive: true })
    mkdirSync(join(conversations, "bindings"), { recursive: true })
    writeFileSync(join(conversations, "placements", "here.json"), "{}")
    writeFileSync(join(conversations, "bindings", "host.json"), "{}")
    put("pool", { placed: "peer:any", worker, context: "c" })
    assert.deepEqual(placeOf(conversations, "pool"), {
      placed: "peer:any",
      worker,
      context: "c",
    })
    assert.deepEqual(asEarlierPlaces(conversations, "pool"), ["pool"])
    assert.deepEqual(placeOf(conversations, "pool"), {
      placed: "peer:any",
      worker,
      context: "c",
    })
    assert.deepEqual(asEarlierPlaces(conversations).sort(), ["here", "host"])
    assert.equal(placeOf(conversations, "here"), null)
    assert.deepEqual(placeOf(conversations, "host"), {
      placed: "devbox",
      worker: undefined,
      context: undefined,
    })
    const file = (directory, id) =>
      JSON.parse(readFileSync(join(conversations, directory, `${id}.json`), "utf8"))
    assert.deepEqual(file("placements", "host"), { schemaVersion: 1, host: "devbox" })
    assert.deepEqual(file("placements", "pool"), { schemaVersion: 1, host: "peer:any" })
    assert.deepEqual(file("bindings", "pool"), { schemaVersion: 1, worker, context: "c" })
    assert.equal(existsSync(join(conversations, "placements", "here.json")), false)
    assert.equal(existsSync(join(conversations, "bindings", "host.json")), false)
    assert.deepEqual(readdirOf(join(conversations, "places")), [])
  } finally {
    rmSync(conversations, { recursive: true, force: true })
  }
})

function readdirOf(directory) {
  return existsSync(directory) ? readdirSync(directory).sort() : []
}

test("an older build's record of here is the place record it kept", () => {
  const conversations = mkdtempSync(join(tmpdir(), "stress-older-here-"))
  try {
    asOlderHere(conversations, "main")
    assert.deepEqual(
      JSON.parse(readFileSync(join(conversations, "places", "main.json"), "utf8")),
      { schemaVersion: 1, placed: "here" },
    )
    assert.deepEqual(placeOf(conversations, "main"), {
      placed: "here",
      worker: undefined,
      context: undefined,
    })
  } finally {
    rmSync(conversations, { recursive: true, force: true })
  }
})
