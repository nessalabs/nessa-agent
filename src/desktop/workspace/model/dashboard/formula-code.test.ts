import { describe, expect, it } from "vitest"
import sample from "../../adapters/in-memory/sample-issues.dashboard.json?raw"
import { inputsOf, readDashboard, type Dashboard } from "./dashboard"
import { evaluationBudget } from "./budget"
import { evaluate, formulaHelpers, type Evaluations } from "./evaluate"
import { formulaCode, inputName, listName, traceOf, type TraceTarget } from "./trace"

const helpers = formulaHelpers

function run(
  dashboard: Dashboard,
  target: TraceTarget,
  seen = new Set<string>(),
): unknown {
  const metric = dashboard.metrics.find((each) => each.id === target.metric)
  const source = dashboard.sources.find((each) => each.id === metric?.source)
  if (!metric || !source) throw new Error(`no ${target.metric}`)
  const code = formulaCode(metric, source, target.part)
  const inputs = inputsOf(metric)
  const bound = new Map(
    inputs.map((id) => [
      id,
      seen.has(id) ? undefined : run(dashboard, { metric: id }, new Set([...seen, id])),
    ]),
  )
  const named = inputs.filter((id) => inputName(id) === id)
  const names = [listName(source), ...Object.keys(helpers), "metric", ...named]
  const values = [
    source.rows,
    ...Object.values(helpers),
    (id: string) => bound.get(id),
    ...named.map((id) => bound.get(id)),
  ]
  return new Function(...names, `return (${code})`)(...values)
}

function expectSame(
  dashboard: Dashboard,
  evaluations: Evaluations,
  target: TraceTarget,
): void {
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
      if (value.stage === "graph")
        expect(traceOf(evaluations, target)?.code, where).toBeUndefined()
      else expect(got, where).toBeUndefined()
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
        {
          size: 3,
          labels: ["bug", "ui"],
          note: "Flaky / CI",
          team: null,
          flag: true,
          mixed: ["a", "b"],
          opened: "2026-01-05",
          shut: "2026-01-09",
        },
        {
          size: 3,
          labels: ["bug"],
          note: null,
          team: "core",
          flag: false,
          mixed: "b",
          opened: "2026-01-06",
          shut: "soon",
        },
        {
          size: 5,
          labels: ["ui"],
          note: "ok",
          team: "core",
          flag: true,
          mixed: 7,
          opened: "2026-01-20",
        },
        {
          size: 8,
          labels: [],
          team: "web",
          mixed: null,
          opened: "not a date",
          shut: "2026-02-01",
        },
        { size: "8", team: "web", flag: true, opened: "2026-02-02", shut: "2026-02-03" },
        { size: 2, labels: ["bug", "bug"], "closed at": "2026-02-04", constructor: "x" },
      ],
    },
  ],
  metrics: [
    {
      id: "bySize",
      label: "By size",
      description: "d",
      source: "items",
      formula: { countBy: { field: "size" } },
    },
    {
      id: "uiOfBugs",
      label: "UI of bugs",
      description: "d",
      source: "items",
      formula: { countBy: { field: "labels", where: { labels: "bug" } } },
    },
    {
      id: "slash",
      label: "Slash",
      description: "d",
      source: "items",
      formula: { count: { where: { note: { contains: "Y /" } } } },
    },
    {
      id: "noTeam",
      label: "No team",
      description: "d",
      source: "items",
      formula: { count: { where: { team: null } } },
    },
    {
      id: "notCore",
      label: "Not core",
      description: "d",
      source: "items",
      formula: { count: { where: { team: { not: "core" } } } },
    },
    {
      id: "byFlag",
      label: "By flag",
      description: "d",
      source: "items",
      formula: { countBy: { field: "flag" } },
    },
    {
      id: "byMixed",
      label: "By mixed",
      description: "d",
      source: "items",
      formula: { countBy: { field: "mixed" } },
    },
    {
      id: "hasB",
      label: "Has b",
      description: "d",
      source: "items",
      formula: { count: { where: { mixed: { contains: "b" } } } },
    },
    {
      id: "bugs",
      label: "Bugs",
      description: "d",
      source: "items",
      formula: { count: { where: { labels: "bug" } } },
    },
    {
      id: "none",
      label: "None",
      description: "d",
      source: "items",
      formula: { count: { where: { team: "nobody" } } },
    },
    {
      id: "bugsOfNone",
      label: "Bugs of none",
      description: "d",
      source: "items",
      format: "percent",
      formula: { ratio: { of: "bugs", to: "none" } },
    },
    {
      id: "daysOpen",
      label: "Days open",
      description: "d",
      source: "items",
      format: "days",
      formula: { median: { daysBetween: ["opened", "shut"] } },
    },
    {
      id: "weekly",
      label: "Weekly",
      description: "d",
      source: "items",
      formula: { perWeek: { field: "opened" } },
    },
    {
      id: "open-bugs",
      label: "Open bugs",
      description: "d",
      source: "items",
      formula: { count: { where: { labels: "bug", "closed at": null } } },
    },
    {
      id: "median",
      label: "Median clash",
      description: "d",
      source: "items",
      formula: { count: { where: { "closed at": { not: null } } } },
    },
    {
      id: "share",
      label: "Share",
      description: "d",
      source: "items",
      format: "percent",
      formula: { ratio: { of: "open-bugs", to: "median" } },
    },
    {
      id: "byConstructor",
      label: "By constructor",
      description: "d",
      source: "items",
      formula: { countBy: { field: "constructor" } },
    },
    {
      id: "byToString",
      label: "By toString",
      description: "d",
      source: "items",
      formula: { count: { where: { toString: { not: "x" } } } },
    },
    {
      id: "noWeeks",
      label: "No weeks",
      description: "d",
      source: "items",
      formula: { perWeek: { field: "nothing" } },
    },
    {
      id: "someTeams",
      label: "Some",
      description: "d",
      source: "items",
      formula: { count: { where: { team: ["web", "core"] } } },
    },
  ],
  blocks: [],
})

describe("the code the panel shows", () => {
  for (const [name, text] of [
    ["the sample", sample],
    ["edge cases", edge],
    [
      "a source named like its rows",
      edge
        .replace('"id":"items"', '"id":"row"')
        .replaceAll('"source":"items"', '"source":"row"'),
    ],
    [
      "names that are not plain code",
      edge
        .replace('"id":"items"', '"id":"cases"')
        .replaceAll('"source":"items"', '"source":"cases"'),
    ],
    ["a chain past the depth budget, and a loop", chained],
  ] as const)
    it(`[DASHBOARD-002|test|shown-code-gives-shown-number] works out the very number the dashboard shows, for every metric and part of ${name}`, () => {
      const read = readDashboard(text)
      if (read.kind !== "read") throw new Error(read.problem)
      const evaluations = evaluate(read.dashboard)
      const all = targets(evaluations)
      expect(all.length).toBeGreaterThan(5)
      for (const target of all) expectSame(read.dashboard, evaluations, target)
    })
})

const ratioOf = (id: string, of: string, to: string) => ({
  id,
  label: id,
  description: id,
  source: "items",
  formula: { ratio: { of, to } },
})

const chained = JSON.stringify({
  format: "nessa.dashboard/1",
  title: "Chain",
  sources: [{ id: "items", name: "Items", file: "items.json", rows: [{ size: 1 }] }],
  metrics: [
    { id: "m0", label: "m0", description: "m0", source: "items", formula: { count: {} } },
    ...Array.from({ length: evaluationBudget.depth + 2 }, (_, at) =>
      ratioOf(`m${at + 1}`, `m${at}`, "m0"),
    ),
    ratioOf("a", "b", "m0"),
    ratioOf("b", "a", "m0"),
    ratioOf("c", "a", "m0"),
  ],
  blocks: [],
})

describe("a field named like an object's built-ins", () => {
  it("reads only what the row holds", () => {
    const read = readDashboard(edge)
    if (read.kind !== "read") throw new Error(read.problem)
    const evaluations = evaluate(read.dashboard)
    const groups = evaluations.get("byConstructor")?.value
    expect(groups?.kind === "groups" ? groups.parts.map((part) => part.key) : []).toEqual(
      ["x"],
    )
    const kept = evaluations.get("byToString")?.value
    expect(kept?.kind === "number" ? kept.value : undefined).toBe(6)
  })
})

describe("a filter list", () => {
  it("must name at least one value", () => {
    const text = edge.replace('{"team":["web","core"]}', '{"team":[]}')
    expect(text).not.toBe(edge)
    const read = readDashboard(text)
    expect(read.kind).toBe("unreadable")
  })
})

describe("a theme", () => {
  it("[DASHBOARD-006|test|unknown-theme-refused] is one of the built-in ones", () => {
    const blue = readDashboard(
      edge.replace('"title":"Edges"', '"title":"Edges","theme":"blue"'),
    )
    expect(blue.kind === "read" ? blue.dashboard.theme : undefined).toBe("blue")
    const other = readDashboard(
      edge.replace('"title":"Edges"', '"title":"Edges","theme":"neon"'),
    )
    expect(other.kind).toBe("unreadable")
  })
})
