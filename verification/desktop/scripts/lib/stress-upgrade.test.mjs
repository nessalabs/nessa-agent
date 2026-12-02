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
import { test } from "node:test"

import { asEarlierPlaces, asOlderHere, placeOf } from "./stress-upgrade.mjs"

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
