import assert from "node:assert/strict"
import { test } from "node:test"
import { reviewFailures, section } from "./check.mjs"
import { isUiSource } from "./ui-sources.mjs"

const ui = ["src/desktop/teams/ui/team-page.tsx", "crates/a/src/lib.rs"]
const body = (inside) =>
  `**Before:** a\n\n## Looks like the app\n\n${inside}\n\n## Tradeoffs and follow-ups\n\nNone`
const shot = "![teams, dark](https://example.test/a.png)"

test("a change that no one sees needs no visual review", () => {
  assert.deepEqual(reviewFailures(["crates/a/src/lib.rs", "docs/x.md"], ""), [])
  assert.deepEqual(reviewFailures(["src/desktop/teams/model/tree.ts"], ""), [])
})

test("a UI change needs the section, a screenshot and a clean verdict", () => {
  assert.match(
    reviewFailures(ui, "**Before:** a")[0],
    /no "## Looks like the app" section/,
  )
  assert.deepEqual(
    reviewFailures(ui, body(`${shot}\n\n**Verdict:** clean (round 2)`)),
    [],
  )
  assert.deepEqual(
    reviewFailures(
      ui,
      body(`<img src="https://example.test/a.png" width="400">\n**verdict:** Clean`),
    ),
    [],
  )
  const noShot = reviewFailures(ui, body("**Verdict:** clean"))
  assert.equal(noShot.length, 1)
  assert.match(noShot[0], /no screenshot/)
  const open = reviewFailures(ui, body(`${shot}\n\n**Verdict:** 2 findings open`))
  assert.equal(open.length, 1)
  assert.match(open[0], /Verdict/)
})

test("the template's comments and other sections do not count", () => {
  const commented = body(`<!-- ${shot}\n**Verdict:** clean -->`)
  assert.equal(reviewFailures(ui, commented).length, 2)
  const elsewhere = `## Looks like the app\n\nTODO\n\n## How we checked it\n\n${shot}\n**Verdict:** clean`
  assert.equal(reviewFailures(ui, elsewhere).length, 2)
  assert.equal(section("no section here"), null)
})

test("a verdict must be exactly clean, outside fences, under a heading that may say more", () => {
  assert.deepEqual(
    reviewFailures(ui, `## Looks like the app (Teams)\n\n${shot}\n**Verdict:** clean`),
    [],
  )
  assert.equal(
    reviewFailures(ui, body(`${shot}\n**Verdict:** clean-ish, 2 open`)).length,
    1,
  )
  assert.equal(reviewFailures(ui, body(`${shot}\n**Verdict:** clean, 2 open`)).length, 1)
  const fenced = body("```\n![a](https://example.test/a.png)\n**Verdict:** clean\n```")
  assert.equal(reviewFailures(ui, fenced).length, 2)
  assert.equal(reviewFailures(ui, body(`<!-- ${shot}\n**Verdict:** clean`)).length, 2)
})

test("a UI source that changes nothing seen says so, with why", () => {
  assert.deepEqual(
    reviewFailures(ui, body("**Verdict:** no visible change: renames a prop")),
    [],
  )
  assert.equal(reviewFailures(ui, body("**Verdict:** no visible change")).length, 2)
  assert.deepEqual(reviewFailures(["src/desktop/teams/ui/teams-ui.test.tsx"], ""), [])
  assert.deepEqual(reviewFailures(["src/ui/button.stories.tsx"], ""), [])
})

test("UI sources are views, styles, pages and the kit pin", () => {
  for (const path of [
    "src/desktop/teams/ui/team-page.tsx",
    "src/conversation/ui/said.css",
    "teams-preview.html",
    "nessa-ui-revision",
  ])
    assert.equal(isUiSource(path), true, path)
  for (const path of [
    "src/desktop/teams/model/tree.ts",
    "docs/a.md",
    "crates/x/src/a.rs",
  ])
    assert.equal(isUiSource(path), false, path)
})

test("a verdict names no open finding, and there is only one", () => {
  assert.equal(
    reviewFailures(ui, body(`${shot}\n**Verdict:** clean (2 blockers open)`)).length,
    1,
  )
  assert.deepEqual(reviewFailures(ui, body(`${shot}\n**Verdict:** clean (round 3)`)), [])
  const two = body(`**Verdict:** 2 findings open\n**Verdict:** no visible change: a prop`)
  assert.match(reviewFailures(ui, two)[0], /2 verdict lines/)
})
