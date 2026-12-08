import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { test } from "node:test"
import { STEPS, junit, readTags } from "./stress-junit.mjs"

const PUSH = /failures\.push\(|\b(say|fail)\(/

test("every tag names a failure its step file says once, inside a failure push", () => {
  for (const [kind, tags] of Object.entries(readTags())) {
    const lines = readFileSync(join(STEPS, `${kind}.mjs`), "utf8").split("\n")
    for (const tag of tags) {
      const at = lines.flatMap((line, index) => (line.includes(tag.says) ? [index] : []))
      assert.equal(at.length, 1, `${kind}: "${tag.says}" is on ${at.length} lines`)
      const call = lines.slice(Math.max(0, at[0] - 2), at[0] + 1).join("\n")
      assert.match(call, PUSH, `${kind}:${at[0] + 1} is not a failure push`)
    }
  }
})

test("a tag is one rule and one scenario of the rule-tag form", () => {
  for (const tags of Object.values(readTags()))
    for (const tag of tags) {
      assert.match(tag.rule, /^[A-Z][A-Z0-9]*-\d+$/)
      assert.match(tag.scenario, /^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$/)
      assert.deepEqual(Object.keys(tag).sort(), ["rule", "says", "scenario"])
    }
})

const tags = {
  usageSummary: [{ rule: "USESUM-003", scenario: "member-refused", says: "x" }],
}
const run = (results) => [{ label: "shard-1", result: { results } }]
const cases = (xml) =>
  [
    ...xml.matchAll(
      /<testcase classname="conversation-stress" name="([^"]+)"(\/>|>(.*?)<\/testcase>)/g,
    ),
  ].map(([, name, , body]) => ({ name, body: body ?? "" }))

test("a tagged step that held credits its scenario, and nothing else is tagged", () => {
  const xml = junit(
    run([
      { name: "setup", ok: true, failures: [] },
      { name: "004 usageSummary", engine: "chromium", ok: true, failures: [] },
      { name: "005 usageTab", engine: "chromium", ok: true, failures: [] },
    ]),
    tags,
  )
  assert.deepEqual(
    cases(xml).map((each) => each.name),
    [
      "stress shard-1 setup",
      "stress shard-1 004 usageSummary chromium",
      "[USESUM-003|test|member-refused] stress shard-1 004 usageSummary chromium",
      "stress shard-1 005 usageTab chromium",
    ],
  )
  assert.ok(cases(xml).every((each) => each.body === ""))
})

test("a tagged step that failed fails its scenario with what it said", () => {
  const xml = junit(
    run([{ name: "004 usageSummary", ok: false, failures: ["a member reading <it>"] }]),
    tags,
  )
  const tagged = cases(xml).find((each) => each.name.startsWith("[USESUM-003"))
  assert.match(tagged.body, /^<failure message="a member reading &lt;it&gt;">/)
})

test("a tagged step that did not run is skipped, never passed", () => {
  for (const entry of [
    {
      name: "004 usageSummary",
      ok: false,
      cannotRun: true,
      error: "not run: 003 x did not hold",
    },
    { name: "004 usageSummary", ok: false, skipped: "no model provider" },
  ]) {
    const tagged = cases(junit(run([entry]), tags)).find((each) =>
      each.name.startsWith("[USESUM-003"),
    )
    assert.match(tagged.body, /^<skipped /)
  }
})
