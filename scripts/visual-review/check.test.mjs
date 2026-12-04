import assert from "node:assert/strict"
import { test } from "node:test"
import { reviewFailures, section } from "./check.mjs"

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
