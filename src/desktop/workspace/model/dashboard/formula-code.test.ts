import { describe, expect, it } from "vitest"
import sample from "../../adapters/in-memory/sample-issues.dashboard.json?raw"
import { readDashboard, type Cell, type Dashboard } from "./dashboard"
import { evaluate, weekOf, type Evaluations } from "./evaluate"
import { formulaCode, type TraceTarget } from "./trace"

const day = 86_400_000

const helpers = {
  countBy: (values: readonly unknown[]) => {
    const counts = new Map<string, number>()
    for (const value of values) if (value != null) counts.set(String(value), (counts.get(String(value)) ?? 0) + 1)
    return [...counts].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
  },
  countByWeek: (weeks: readonly (string | undefined)[]) => {
    const counts = new Map<string, number>()
    for (const week of weeks) if (week !== undefined) counts.set(week, (counts.get(week) ?? 0) + 1)
    return counts
  },
  median: (values: readonly number[]) => {
    const sorted = [...values].sort((a, b) => a - b)
    const middle = Math.floor(sorted.length / 2)
    return sorted.length % 2 === 1
      ? sorted[middle]
      : ((sorted[middle - 1] ?? 0) + (sorted[middle] ?? 0)) / 2
  },
  daysBetween: (from: string, until: string) =>
    Math.round((Date.parse(`${until.slice(0, 10)}T00:00:00Z`) - Date.parse(`${from.slice(0, 10)}T00:00:00Z`)) / day),
  weekOf: (cell: Cell) => weekOf(cell),
  has: (cell: Cell, value: unknown) => (Array.isArray(cell) ? cell.includes(value as string) : cell === value),
}

function run(dashboard: Dashboard, target: TraceTarget, seen = new Set<string>()): unknown {
  const metric = dashboard.metrics.find((each) => each.id === target.metric)
  const source = dashboard.sources.find((each) => each.id === metric?.source)
  if (!metric || !source) throw new Error(`no ${target.metric}`)
  const code = formulaCode(metric, source, target.part)
  const inputs = "ratio" in metric.formula ? [metric.formula.ratio.of, metric.formula.ratio.to] : []
  const bound = Object.fromEntries(
    inputs.map((id) => [id, seen.has(id) ? Number.NaN : run(dashboard, { metric: id }, new Set([...seen, id]))]),
  )
  const names = [source.id, ...Object.keys(helpers), ...inputs]
  const values = [source.rows, ...Object.values(helpers), ...inputs.map((id) => bound[id])]
  return new Function(...names, `return (${code})`)(...values)
}

function expectSame(dashboard: Dashboard, evaluations: Evaluations, target: TraceTarget): void {
  const evaluation = evaluations.get(target.metric)
  if (!evaluation) throw new Error(`no ${target.metric}`)
  const { value, metric } = evaluation
  const got = run(dashboard, target)
  const where = JSON.stringify(target)
  if (target.part !== undefined) {
    const parts = value.kind === "groups" || value.kind === "series" ? value.parts : []
    expect(got, where).toBe(parts.find((part) => part.key === target.part)?.value)
    return
  }
  switch (value.kind) {
    case "number":
      expect(got, where).toBe(
        metric.format === "percent" && value.value !== undefined ? Math.round(value.value * 100) : value.value,
      )
      return
    case "rows":
      expect(got, where).toBe(value.rows.length)
      return
    case "groups":
      expect(got, where).toEqual(value.parts.map((part) => [part.key, part.value]))
      return
    case "series":
      expect(got, where).toEqual(
        new Map(value.parts.filter((part) => part.value > 0).map((part) => [part.key, part.value])),
      )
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
        { size: 3, labels: ["bug", "ui"], note: "Flaky / CI", team: null },
        { size: 3, labels: ["bug"], note: null, team: "core" },
        { size: 5, labels: ["ui"], note: "ok", team: "core" },
        { size: 8, labels: [], team: "web" },
      ],
    },
  ],
  metrics: [
    { id: "bySize", label: "By size", description: "d", source: "items", formula: { countBy: { field: "size" } } },
    { id: "uiOfBugs", label: "UI of bugs", description: "d", source: "items", formula: { countBy: { field: "labels", where: { labels: "bug" } } } },
    { id: "slash", label: "Slash", description: "d", source: "items", formula: { count: { where: { note: { matches: "y /" } } } } },
    { id: "noTeam", label: "No team", description: "d", source: "items", formula: { count: { where: { team: null } } } },
    { id: "notCore", label: "Not core", description: "d", source: "items", formula: { count: { where: { team: { not: "core" } } } } },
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
