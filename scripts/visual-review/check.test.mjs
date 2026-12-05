import assert from "node:assert/strict"
import { test } from "node:test"
import { reviewFailures, section } from "./check.mjs"
import { isUiSource } from "./ui-sources.mjs"

const A = "a1b2c3d4e5f60718293a4b5c6d7e8f9012345678"
const B = "b1b2c3d4e5f60718293a4b5c6d7e8f9012345678"
const reviewed = (sha = A) => `**Reviewed head:** \`${sha.slice(0, 12)}\``
const ui = ["src/desktop/teams/ui/team-page.tsx", "crates/a/src/lib.rs"]
const body = (inside, sha = A) =>
  `**Before:** a\n\n## Looks like the app\n\n${inside}\n${sha ? reviewed(sha) : ""}\n\n## Tradeoffs and follow-ups\n\nNone`
const shot = "![teams, dark](https://example.test/a.png)"

test("a change that no one sees needs no visual review", () => {
  assert.deepEqual(reviewFailures(["crates/a/src/lib.rs", "docs/x.md"], "", A), [])
  assert.deepEqual(reviewFailures(["src/desktop/teams/model/tree.ts"], "", A), [])
})

test("a UI change needs the section, a screenshot and a clean verdict", () => {
  assert.match(
    reviewFailures(ui, "**Before:** a", A)[0],
    /no "## Looks like the app" section/,
  )
  assert.deepEqual(
    reviewFailures(ui, body(`${shot}\n\n**Verdict:** clean (round 2)`), A),
    [],
  )
  assert.deepEqual(
    reviewFailures(
      ui,
      body(`<img src="https://example.test/a.png" width="400">\n**verdict:** Clean`),
      A,
    ),
    [],
  )
  const noShot = reviewFailures(ui, body("**Verdict:** clean"), A)
  assert.equal(noShot.length, 1)
  assert.match(noShot[0], /no screenshot/)
  const open = reviewFailures(ui, body(`${shot}\n\n**Verdict:** 2 findings open`), A)
  assert.equal(open.length, 1)
  assert.match(open[0], /Verdict/)
})

test("the template's comments and other sections do not count", () => {
  const commented = body(`<!-- ${shot}\n**Verdict:** clean -->`)
  assert.equal(reviewFailures(ui, commented, A).length, 2)
  const elsewhere = `## Looks like the app\n\nTODO\n${reviewed()}\n\n## How we checked it\n\n${shot}\n**Verdict:** clean`
  assert.equal(reviewFailures(ui, elsewhere, A).length, 2)
  assert.equal(section("no section here"), null)
})

test("a verdict must be exactly clean, outside fences, under a heading that may say more", () => {
  assert.deepEqual(
    reviewFailures(
      ui,
      `## Looks like the app (Teams)\n\n${shot}\n**Verdict:** clean\n${reviewed()}`,
      A,
    ),
    [],
  )
  assert.equal(
    reviewFailures(ui, body(`${shot}\n**Verdict:** clean-ish, 2 open`), A).length,
    1,
  )
  assert.equal(
    reviewFailures(ui, body(`${shot}\n**Verdict:** clean, 2 open`), A).length,
    1,
  )
  const fenced = body("```\n![a](https://example.test/a.png)\n**Verdict:** clean\n```")
  assert.equal(reviewFailures(ui, fenced, A).length, 2)
  assert.equal(reviewFailures(ui, body(`<!-- ${shot}\n**Verdict:** clean`), A).length, 3)
})

test("a UI source that changes nothing seen says so, with why", () => {
  assert.deepEqual(
    reviewFailures(ui, body("**Verdict:** no visible change: renames a prop"), A),
    [],
  )
  assert.equal(reviewFailures(ui, body("**Verdict:** no visible change"), A).length, 2)
  assert.deepEqual(reviewFailures(["src/desktop/teams/ui/teams-ui.test.tsx"], "", A), [])
  assert.deepEqual(reviewFailures(["src/ui/button.stories.tsx"], "", A), [])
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
    reviewFailures(ui, body(`${shot}\n**Verdict:** clean (2 blockers open)`), A).length,
    1,
  )
  assert.deepEqual(
    reviewFailures(ui, body(`${shot}\n**Verdict:** clean (round 3)`), A),
    [],
  )
  const two = body(`**Verdict:** 2 findings open\n**Verdict:** no visible change: a prop`)
  assert.match(reviewFailures(ui, two, A)[0], /2 verdict lines/)
})

test("a review covers the head it names, and a new push needs a new review", () => {
  const clean = body(`${shot}\n**Verdict:** clean`, A)
  assert.deepEqual(reviewFailures(ui, clean, A), [])
  const later = reviewFailures([...ui, "src/desktop/teams/ui/teams.css"], clean, B)
  assert.equal(later.length, 1)
  assert.match(later[0], /covers a1b2c3d4e5f6, not the head b1b2c3d4e5f6/)
  assert.deepEqual(reviewFailures(ui, body(`${shot}\n**Verdict:** clean`, B), B), [])
  const unseen = body("**Verdict:** no visible change: renames a prop", A)
  assert.deepEqual(reviewFailures(ui, unseen, A), [])
  assert.equal(reviewFailures(ui, unseen, B).length, 1)
})

test("the reviewed head is one line of at least seven hex digits", () => {
  const none = body(`${shot}\n**Verdict:** clean`, null)
  assert.match(reviewFailures(ui, none, A)[0], /exactly one "\*\*Reviewed head:\*\*/)
  const short = body(`${shot}\n**Verdict:** clean\n**Reviewed head:** a1b2c3`, null)
  assert.equal(reviewFailures(ui, short, A).length, 1)
  const two = body(`${shot}\n**Verdict:** clean\n${reviewed(B)}`, A)
  assert.match(reviewFailures(ui, two, A)[0], /it has 2/)
})
