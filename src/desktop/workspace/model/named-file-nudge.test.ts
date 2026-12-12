import { readFileSync } from "node:fs"
import { expect, it } from "vitest"
import { nudgeList, nudgeNames } from "./named-file-nudge"

// The gateway's own cases: its test writes these, this one reads them.
const shared = JSON.parse(
  readFileSync(
    new URL(
      "../../../../crates/nessa-conversation/tests/fixtures/named-file-nudge.json",
      import.meta.url,
    ),
    "utf8",
  ),
) as {
  cases: { settled: string; execution: string; names: string[]; heading: string }[]
}

it("reads the gateway's nudge: its id and the names on its first line", () => {
  for (const case_ of shared.cases) {
    const text = `${case_.heading}\nShow each with publish_file, then refer to it by its name.`
    expect(nudgeNames(case_.execution, text)).toEqual(case_.names)
  }
})

it("reads nothing else as a nudge", () => {
  const { heading, execution } = shared.cases[0]
  expect(nudgeNames("turn-1", heading)).toBeNull()
  expect(nudgeNames("nudge-", heading)).toBeNull()
  expect(nudgeNames(execution, `Look:\n${heading}`)).toBeNull()
  expect(nudgeNames(execution, "report.md")).toBeNull()
})

it("lists the names the way a person says them", () => {
  expect(nudgeList(["report.md"])).toBe("report.md")
  expect(nudgeList(["a.md", "b.md"])).toBe("a.md and b.md")
  expect(nudgeList(["a.md", "b.md", "c.md"])).toBe("a.md, b.md and c.md")
})
