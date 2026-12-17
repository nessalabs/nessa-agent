import { describe, expect, it } from "vitest"
import sample from "../../adapters/in-memory/sample-issues.dashboard.json?raw"
import { readDashboard, type Dashboard } from "./dashboard"
import { evaluate, formulaHelpers, type Evaluations } from "./evaluate"
import { formulaCode, type TraceTarget } from "./trace"

const helpers = formulaHelpers

function run(dashboard: Dashboard, target: TraceTarget, seen = new Set<string>()): unknown {
  const metric = dashboard.metrics.find((each) => each.id === target.metric)
  const source = dashboard.sources.find((each) => each.id === metric?.source)
  if (!metric || !source) throw new Error(`no ${target.metric}`)
  const code = formulaCode(metric, source, target.part)
  const inputs = "ratio" in metric.formula ? [metric.formula.ratio.of, metric.formula.ratio.to] : []
  const bound = Object.fromEntries(
    inputs.map((id) => [id, seen.has(id) ? undefined : run(dashboard, { metric: id }, new Set([...seen, id]))]),
  )
  const names = [source.id, ...Object.keys(helpers), ...inputs]
  const values = [source.rows, ...Object.values(helpers), ...inputs.map((id) => bound[id])]
  return new Function(...names, `return (${code})`)(...values)
}

function expectSame(dashboard: Dashboard, evaluations: Evaluations, target: TraceTarget): void {
  const evaluation = evaluations.get(target.metric)
  if (!evaluation) throw new Error(`no ${target.metric}`)
  const { value } = evaluation
  const got = run(dashboard, target)
  const where = JSON.stringify(target)
  if (target.part !== undefined) {
    const parts = value.kind === "groups" || value.kind === "series" ? value.parts : []
    expect(got, where).toBe(parts.find((part) => part.key === target.part)?.value)
    return
  }
  switch (value.kind) {
    case "number":
      expect(got, where).toBe(value.value)
      return
    case "rows":
      expect(got, where).toBe(value.rows.length)
      return
    case "groups":
      expect(got, where).toEqual(value.parts.map((part) => [part.key, part.value]))
      return
    case "series":
      expect(got, where).toEqual(value.parts.map((part) => [part.key, part.value]))
      return
    case "problem":
      return
  }
}

function targets(evaluations: Evaluations): TraceTarget[] {
  return [...evaluations.values()].flatMap(({ metric, value }) => [
    { metric: metric.id },
    ...(value.kind === "groups" || value.kind === "series"
      ? value.parts.map((part) => ({ metric: metric.id, part: part.key }))
      : []),
  ])
}

const edge = JSON.stringify({
  format: "nessa.dashboard/1",
  title: "Edges",
  sources: [
    {
      id: "items",
      name: "Items",
      file: "items.json",
      rows: [
        { size: 3, labels: ["bug", "ui"], note: "Flaky / CI", team: null, flag: true, mixed: ["a", "b"], opened: "2026-01-05", shut: "2026-01-09" },
        { size: 3, labels: ["bug"], note: null, team: "core", flag: false, mixed: "b", opened: "2026-01-06", shut: "soon" },
        { size: 5, labels: ["ui"], note: "ok", team: "core", flag: true, mixed: 7, opened: "2026-01-20" },
        { size: 8, labels: [], team: "web", mixed: null, opened: "not a date", shut: "2026-02-01" },
        { size: "8", team: "web", flag: true, opened: "2026-02-02", shut: "2026-02-03" },
      ],
    },
  ],
  metrics: [
    { id: "bySize", label: "By size", description: "d", source: "items", formula: { countBy: { field: "size" } } },
    { id: "uiOfBugs", label: "UI of bugs", description: "d", source: "items", formula: { countBy: { field: "labels", where: { labels: "bug" } } } },
    { id: "slash", label: "Slash", description: "d", source: "items", formula: { count: { where: { note: { matches: "y /" } } } } },
    { id: "noTeam", label: "No team", description: "d", source: "items", formula: { count: { where: { team: null } } } },
    { id: "notCore", label: "Not core", description: "d", source: "items", formula: { count: { where: { team: { not: "core" } } } } },
    { id: "byFlag", label: "By flag", description: "d", source: "items", formula: { countBy: { field: "flag" } } },
    { id: "byMixed", label: "By mixed", description: "d", source: "items", formula: { countBy: { field: "mixed" } } },
    { id: "exactB", label: "Exactly b", description: "d", source: "items", formula: { count: { where: { mixed: { matches: "^b$" } } } } },
    { id: "bugs", label: "Bugs", description: "d", source: "items", formula: { count: { where: { labels: "bug" } } } },
    { id: "none", label: "None", description: "d", source: "items", formula: { count: { where: { team: "nobody" } } } },
    { id: "bugsOfNone", label: "Bugs of none", description: "d", source: "items", format: "percent", formula: { ratio: { of: "bugs", to: "none" } } },
    { id: "daysOpen", label: "Days open", description: "d", source: "items", format: "days", formula: { median: { daysBetween: ["opened", "shut"] } } },
    { id: "weekly", label: "Weekly", description: "d", source: "items", formula: { perWeek: { field: "opened" } } },
    { id: "someTeams", label: "Some", description: "d", source: "items", formula: { count: { where: { team: ["web", "core"] } } } },
  ],
  blocks: [],
})

describe("the code the panel shows", () => {
  for (const [name, text] of [
    ["the sample", sample],
    ["edge cases", edge],
  ] as const)
    it(`works out the very number the dashboard shows, for every metric and part of ${name}`, () => {
      const read = readDashboard(text)
      if (read.kind !== "read") throw new Error(read.problem)
      const evaluations = evaluate(read.dashboard)
      const all = targets(evaluations)
      expect(all.length).toBeGreaterThan(5)
      for (const target of all) expectSame(read.dashboard, evaluations, target)
    })
})
