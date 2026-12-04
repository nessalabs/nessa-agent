import assert from "node:assert/strict"
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"
import { brotliDecompressSync, gunzipSync } from "node:zlib"

import {
  precompressAssets,
  precompressAssetsSync,
  smallestCompressed,
} from "./precompress-web.mjs"

function assets(t, files) {
  const directory = mkdtempSync(join(tmpdir(), "nessa-precompress-"))
  t.after(() => rmSync(directory, { recursive: true, force: true }))
  for (const [name, contents] of Object.entries(files))
    writeFileSync(join(directory, name), contents)
  return directory
}

const script = "export const row = () => 'a row of the sidebar';\n".repeat(200)

test("text assets get a brotli and a gzip copy that decode to the same bytes", async (t) => {
  const directory = assets(t, { "desktop-abc.js": script, "desktop-abc.css": script })
  const written = await precompressAssets(directory)
  assert.deepEqual(written, [
    "desktop-abc.css.br",
    "desktop-abc.css.gz",
    "desktop-abc.js.br",
    "desktop-abc.js.gz",
  ])
  const plain = readFileSync(join(directory, "desktop-abc.js"))
  assert.deepEqual(
    brotliDecompressSync(readFileSync(join(directory, "desktop-abc.js.br"))),
    plain,
  )
  assert.deepEqual(gunzipSync(readFileSync(join(directory, "desktop-abc.js.gz"))), plain)
})

test("small, already compressed and incompressible files are left plain", async (t) => {
  const random = Buffer.from(
    Array.from({ length: 4096 }, (_, index) => (index * 2654435761) >>> 24),
  )
  const directory = assets(t, {
    "tiny.js": "x".repeat(smallestCompressed - 1),
    "font.woff2": script,
    "photo.png": script,
    "noise.js": random,
  })
  const written = await precompressAssets(directory)
  assert.ok(!written.some((name) => name.startsWith("tiny.js")))
  assert.ok(!written.some((name) => name.startsWith("font.woff2")))
  assert.ok(!written.some((name) => name.startsWith("photo.png")))
  for (const name of written) {
    const copy = readFileSync(join(directory, name))
    const base = readFileSync(join(directory, name.replace(/\.(br|gz)$/, "")))
    assert.ok(copy.length < base.length, name)
  }
})

test("stale copies are replaced, and an asset that only looks like a copy is kept", async (t) => {
  const directory = assets(t, {
    "desktop-abc.js": script,
    "desktop-abc.js.br": "stale",
    "archive.gz": "an asset of its own",
  })
  await precompressAssets(directory)
  assert.notEqual(readFileSync(join(directory, "desktop-abc.js.br"), "utf8"), "stale")
  assert.equal(readFileSync(join(directory, "archive.gz"), "utf8"), "an asset of its own")
  assert.ok(readdirSync(directory).includes("archive.gz"))
})

test("the synchronous form runs the same work in a child process", (t) => {
  const directory = assets(t, { "desktop-abc.js": script })
  assert.deepEqual(precompressAssetsSync(directory), [
    "desktop-abc.js.br",
    "desktop-abc.js.gz",
  ])
})
