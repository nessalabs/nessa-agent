import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import test from "node:test"

import {
  composerBudgetViolations,
  declaredCapFallbacks,
  declaredNoticeCap,
  noticeRules,
} from "./composer-budget.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")
const read = (path) => readFileSync(join(root, path), "utf8")

test("the ceiling holds at every size the window can be", () => {
  const cap = declaredNoticeCap(read("src/styles.css"))
  assert.notEqual(cap, null, "styles.css no longer caps the notice strip")
  const window = JSON.parse(read("src-tauri/panel/tauri.conf.json")).app.windows.find(
    (window) => window.label === "main",
  )
  assert.equal(window.minHeight, 320)
  assert.equal(window.minWidth, 420)
  for (const height of [window.minHeight, 420, window.height]) {
    assert.ok(
      cap(height) <= height / 3,
      `at ${height}px the notices may take ${cap(height)}px`,
    )
  }
  assert.equal(Math.round(cap(window.minHeight)), 107)
})

test("the guess before the host reports a size is the window, not the screen", () => {
  const window = JSON.parse(read("src-tauri/panel/tauri.conf.json")).app.windows.find(
    (window) => window.label === "main",
  )
  const fallbacks = declaredCapFallbacks(read("src/styles.css"))
  const hosted = fallbacks.filter((cap) => /data-host=/.test(cap.selector))
  assert.ok(hosted.length > 0, "the Tauri hosts need a fallback that is not the viewport")
  for (const cap of hosted) {
    assert.equal(cap.fallback, `${window.minHeight}px`)
  }
  for (const host of ["linux", "macos"]) {
    assert.ok(
      hosted.some((cap) => cap.selector.includes(`data-host="${host}"`)),
      `${host} still guesses the viewport`,
    )
  }
  assert.ok(fallbacks.some((cap) => cap.fallback === "100vh"))
})

test("the shipped stylesheet declares the whole contract", () => {
  assert.deepEqual(composerBudgetViolations(read("src/styles.css")), [])
})

test("the ways the ceiling is actually lost are all refused", () => {
  const base = `.nessa-composer-notices { max-height: calc(var(--nessa-window-height, 100vh) / 3); overflow-y: auto; }
    .nessa-composer-notices:empty { display: none; }`
  assert.deepEqual(composerBudgetViolations(base), [])

  const overridden = `${base}
    .nessa-panel .nessa-composer-notices { max-height: 100vh; }`
  assert.match(composerBudgetViolations(overridden)[0], /max-height: 100vh/)

  const inMedia = `${base}
    @media (max-height: 500px) { .nessa-composer-notices { max-height: none; } }`
  assert.match(composerBudgetViolations(inMedia)[0], /max-height: none/)

  const floored = `.nessa-composer-notices { max-height: calc(var(--nessa-window-height, 100vh) / 3); min-height: 400px; overflow-y: auto; }
    .nessa-composer-notices:empty { display: none; }`
  assert.match(composerBudgetViolations(floored)[0], /min-height: 400px/)

  const stopped = `${base}
    .nessa-panel .nessa-composer-notices { overflow-y: visible; }`
  assert.match(composerBudgetViolations(stopped)[0], /vertical overflow to visible/)
})

test("the shorthand the build itself emits is a scrolling box", () => {
  const shorthand = `.nessa-composer-notices { max-height: calc(var(--nessa-window-height, 100vh) / 3); overflow: hidden auto; }
    .nessa-composer-notices:empty { display: none; }`
  assert.deepEqual(composerBudgetViolations(shorthand), [])
})

test("a comment naming the box is not a rule for it", () => {
  const styles = `/* .nessa-composer-notices has a min-height: none of your business */
    .nessa-composer { padding: 0 16px 12px; }`
  assert.deepEqual(noticeRules(styles), [])
  assert.match(composerBudgetViolations(styles)[0], /no rule/)
})

test("half the panel, a fixed number, and no ceiling at all are refused", () => {
  const half = `.nessa-composer-notices { max-height: calc(var(--nessa-window-height, 100vh) / 2); overflow-y: auto; }
    .nessa-composer-notices:empty { display: none; }`
  assert.match(composerBudgetViolations(half)[0], /50% share/)

  const fixed = `.nessa-composer-notices { max-height: 200px; overflow-y: auto; }
    .nessa-composer-notices:empty { display: none; }`
  assert.match(composerBudgetViolations(fixed)[0], /--nessa-window-height/)

  const uncapped = `.nessa-composer-notices { overflow-y: auto; }
    .nessa-composer-notices:empty { display: none; }`
  assert.match(composerBudgetViolations(uncapped)[0], /need a max-height/)

  const unscrolled = `.nessa-composer-notices { max-height: calc(var(--nessa-window-height, 100vh) / 3); }
    .nessa-composer-notices:empty { display: none; }`
  assert.match(composerBudgetViolations(unscrolled)[0], /must scroll/)

  const alwaysThere = `.nessa-composer-notices { max-height: calc(var(--nessa-window-height, 100vh) / 3); overflow-y: auto; }`
  assert.match(composerBudgetViolations(alwaysThere)[0], /display:none/)
})
