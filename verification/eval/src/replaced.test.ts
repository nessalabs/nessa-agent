import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { join } from "node:path"
import { describe, test } from "node:test"
import { evalRoot } from "./capabilities.ts"
import { AREAS } from "./layout.ts"
import { parseReplaced, replacementFailures } from "./replaced.ts"

const listed = (replaced: unknown) =>
  JSON.stringify({
    area: "turns",
    replaced: [{ path: "scripts/smoke-old.mjs", ...(replaced as object) }],
  })

describe("replaced.json", () => {
  test("parses an area's list of old places and the cases that replace them", () => {
    assert.deepEqual(
      parseReplaced(
        listed({
          cases: [{ rule: "TTOKEN-012", scenario: "budget-refusal", tier: "pr" }],
        }),
        "x",
      ),
      {
        area: "turns",
        replaced: [
          {
            path: "scripts/smoke-old.mjs",
            cases: [{ rule: "TTOKEN-012", scenario: "budget-refusal", tier: "pr" }],
          },
        ],
      },
    )
  })

  test("refuses an old place with no replacing case, and every malformed shape", () => {
    const refused: readonly [string, RegExp][] = [
      [listed({ cases: [] }), /must name at least one case/],
      [listed({}), /must name at least one case/],
      [
        listed({ cases: [{ rule: "x", scenario: "a", tier: "pr" }] }),
        /rule must be a rule ID/,
      ],
      [
        listed({ cases: [{ rule: "A-1", scenario: "Not Kebab", tier: "pr" }] }),
        /kebab-case/,
      ],
      [
        listed({ cases: [{ rule: "A-1", scenario: "a", tier: "weekly" }] }),
        /tier must be/,
      ],
      [
        listed({ cases: [{ rule: "A-1", scenario: "a", tier: "pr", note: "" }] }),
        /unknown field note/,
      ],
      [
        listed({
          cases: [
            { rule: "A-1", scenario: "a", tier: "pr" },
            { rule: "A-1", scenario: "a", tier: "pr" },
          ],
        }),
        /names a case twice/,
      ],
      [JSON.stringify({ area: "core", replaced: [] }), /"area" must be one of/],
      [JSON.stringify({ area: "turns" }), /"replaced" must be a list/],
      [
        JSON.stringify({ area: "turns", replaced: [{ path: "", cases: [] }] }),
        /path must/,
      ],
      [
        JSON.stringify({
          area: "turns",
          replaced: [
            { path: "a.mjs", cases: [{ rule: "A-1", scenario: "a", tier: "pr" }] },
            { path: "a.mjs", cases: [{ rule: "A-1", scenario: "b", tier: "pr" }] },
          ],
        }),
        /listed twice/,
      ],
      [JSON.stringify({ area: "turns", replaced: [], extra: 1 }), /unknown field extra/],
    ]
    for (const [text, why] of refused) assert.throws(() => parseReplaced(text, "x"), why)
  })

  test("every area has a replaced.json that parses and names its own area", () => {
    for (const area of AREAS) {
      const path = join(evalRoot, area, "replaced.json")
      assert.equal(parseReplaced(readFileSync(path, "utf8"), path).area, area)
    }
  })
})

describe("replacement failures", () => {
  const replaced = [
    {
      path: "scripts/smoke-old.mjs",
      cases: [
        { rule: "A-1" as const, scenario: "ran", tier: "pr" as const },
        { rule: "A-1" as const, scenario: "skipped", tier: "pr" as const },
        { rule: "A-1" as const, scenario: "unknown", tier: "pr" as const },
        { rule: "A-1" as const, scenario: "absent", tier: "pr" as const },
        { rule: "A-1" as const, scenario: "broke", tier: "pr" as const },
        { rule: "A-1" as const, scenario: "absent", tier: "full" as const },
      ],
    },
  ]
  const results = [
    { rule: "A-1", scenario: "ran", result: { status: "passed" as const } },
    {
      rule: "A-1",
      scenario: "skipped",
      result: { status: "notReached" as const, missing: ["agent.mock" as const] },
    },
    {
      rule: "A-1",
      scenario: "unknown",
      result: { status: "unknown" as const, reason: "stopped" },
    },
    {
      rule: "A-1",
      scenario: "broke",
      result: { status: "failed" as const, message: "broke" },
    },
  ]

  test("fails each case of the tier that was not reached, unknown, or absent", () => {
    assert.deepEqual(
      replacementFailures(replaced, results, "pr").map((failure) => failure.message),
      [
        "replaces scripts/smoke-old.mjs: A-1|skipped was not reached (not reached: agent.mock)",
        "replaces scripts/smoke-old.mjs: A-1|unknown was not reached (unknown: stopped)",
        "replaces scripts/smoke-old.mjs: A-1|absent was not reached (no check produced it)",
      ],
    )
  })

  test("negative control: another tier's cases, and a case reached by any check, add nothing", () => {
    assert.deepEqual(replacementFailures(replaced.slice(0, 0), results, "pr"), [])
    assert.deepEqual(
      replacementFailures(
        [{ path: "a.mjs", cases: [{ rule: "A-1", scenario: "skipped", tier: "pr" }] }],
        [...results, { rule: "A-1", scenario: "skipped", result: { status: "passed" } }],
        "pr",
      ),
      [],
    )
    assert.deepEqual(
      replacementFailures(
        [{ path: "a.mjs", cases: [{ rule: "A-1", scenario: "absent", tier: "full" }] }],
        results,
        "pr",
      ),
      [],
    )
  })
})
