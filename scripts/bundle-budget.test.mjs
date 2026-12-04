import assert from "node:assert/strict"
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import test from "node:test"

import { measurePage, overBudget, startupFiles } from "./bundle-budget.mjs"

const page = `<!doctype html><html><head>
<script type="module" crossorigin src="/assets/desktop-a.js"></script>
<link rel="modulepreload" crossorigin href="/assets/shared-b.js">
<link rel="stylesheet" crossorigin href="/assets/desktop-c.css">
<link rel="icon" href="/assets/icon.png">
<script src="https://example.com/outside.js"></script>
<script>inline()</script>
</head></html>`

test("the startup files are the page's scripts, module preloads and stylesheets", () => {
  assert.deepEqual(startupFiles(page), [
    "assets/desktop-a.js",
    "assets/shared-b.js",
    "assets/desktop-c.css",
  ])
})

test("a page is measured by what it loads before it runs, and checked against its budget", (t) => {
  const dist = mkdtempSync(join(tmpdir(), "nessa-bundle-budget-"))
  t.after(() => rmSync(dist, { recursive: true, force: true }))
  mkdirSync(join(dist, "assets"))
  writeFileSync(join(dist, "desktop.html"), page)
  writeFileSync(join(dist, "assets/desktop-a.js"), "a".repeat(4000))
  writeFileSync(join(dist, "assets/shared-b.js"), "b".repeat(2000))
  writeFileSync(join(dist, "assets/desktop-c.css"), "c".repeat(1000))
  writeFileSync(join(dist, "assets/lazy-d.js"), "d".repeat(9000))
  const measured = { "desktop.html": measurePage(dist, "desktop.html") }
  assert.equal(measured["desktop.html"].js.bytes, 6000)
  assert.equal(measured["desktop.html"].css.bytes, 1000)
  const fits = { pages: { "desktop.html": { js: 10_000, css: 10_000 } } }
  assert.deepEqual(overBudget(measured, fits), [])
  const tight = {
    pages: { "desktop.html": { js: 1, css: 10_000 }, "index.html": { js: 1 } },
  }
  const over = overBudget(measured, tight)
  assert.equal(over.length, 2)
  assert.match(over[0], /^desktop\.html: js \d+ gzip bytes, budget 1 \(\+\d+\)$/)
  assert.equal(over[1], "index.html: no js measured")
  assert.equal(measured["desktop.html"].files, 3)
  assert.deepEqual(overBudget(measured, { pages: { "desktop.html": { files: 3 } } }), [])
  const split = overBudget(measured, { pages: { "desktop.html": { files: 2 } } })
  assert.equal(split.length, 1)
  assert.match(split[0], /^desktop\.html: 3 files before it runs, budget 2/)
})
