import assert from "node:assert/strict"
import { globSync, readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import { fileURLToPath } from "node:url"
import test from "node:test"
import { hasReachViolations } from "./has-reach.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")
const count = (selector) =>
  hasReachViolations("src/a.css", `${selector} { top: 0; }`).length

test("a rule that ends in a tag, anything, or a slot after :has() is refused", () => {
  for (const selector of [
    ".row:has(> .menu) > span",
    ".row:has(.detail) :has(> .leading)",
    ".crumb:has(> :nth-child(4)) > :nth-child(-n + 2)",
    '.view:has(.review) [data-slot="toolbar"]',
    ".row:has(.pill) .chip > :is(span:not([aria-hidden]), svg)",
    ".a:has(.b) .c, .d:has(.e) p",
    ".a:has(.b) [role]",
    ":is(.row:has(.menu) > span)",
    ":where(.row:has(.menu) > span):hover",
    ".row:has(.menu) > :is(.words, svg):hover",
  ])
    assert.equal(count(selector), 1, selector)
})

test("rules inside a rule with :has() are refused", () => {
  const inside = ".a:has(.b) { top: 0; span { top: 0; } }"
  assert.equal(hasReachViolations("src/a.css", inside).length, 1)
})

test("a rule that ends in a name of its own passes", () => {
  for (const selector of [
    ".row:has(> .menu)",
    ".row:has(> .menu) > .words",
    "body:has(.view) :is(.start, .end)",
    '.region:has(.sheet) > [role="log"]',
    "html:has(.page) body",
    ".row > span",
    ".row span:has(> .icon)",
    ".row:has(.menu) > :is(.words, .icon):hover",
    ".row:has(.menu) > :not(:last-child):is(.words, .icon)",
    ":is(.row:has(.menu) > .words)",
    ".row:has(.menu) > span:is(.words)",
  ])
    assert.equal(count(selector), 0, selector)
})

test("the check reads style sheets, and not what they say in comments", () => {
  assert.deepEqual(hasReachViolations("src/a.tsx", ".a:has(.b) p { }"), [])
  assert.deepEqual(hasReachViolations("src/a.css", "/* .a:has(.b) p { } */"), [])
})

test("no style sheet of the app reaches further than it names", () => {
  for (const path of globSync("src/**/*.css", { cwd: root }))
    assert.deepEqual(
      hasReachViolations(path, readFileSync(join(root, path), "utf8")),
      [],
      path,
    )
})
