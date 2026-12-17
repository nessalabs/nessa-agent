import { describe, expect, it } from "vitest"
import sample from "../../adapters/in-memory/sample-issues.dashboard.json?raw"
import { readDashboard, type Dashboard } from "./dashboard"
import { evaluate, formatValue, weekOf } from "./evaluate"
import { formulaCode, resultOf, traceOf } from "./trace"

const rows = [
  {
    number: 1,
    state: "closed",
    labels: ["bug"],
    created: "2026-12-01",
    closed: "2026-12-03",
  },
  {
    number: 2,
    state: "closed",
    labels: ["bug", "ci"],
    created: "2026-12-02",
    closed: "2026-12-02",
  },
  {
    number: 3,
    state: "open",
    labels: ["enhancement"],
    created: "2026-12-08",
    closed: null,
  },
  { number: 4, state: "closed", labels: [], created: "2026-12-09", closed: "2026-12-15" },
]

function small(extra: Record<string, unknown> = {}): string {
  return JSON.stringify({
    format: "nessa.dashboard/1",
    title: "Small",
    sources: [{ id: "issues", name: "Issues", file: "issues.json", rows }],
    metrics: [
      {
        id: "total",
        label: "Issues",
        description: "All",
        source: "issues",
        formula: { count: {} },
      },
      {
        id: "closed",
        label: "Closed",
        description: "Closed",
        source: "issues",
        formula: { count: { where: { state: "closed" } } },
      },
      {
        id: "share",
        label: "Share",
        description: "Share",
        source: "issues",
        format: "percent",
        formula: { ratio: { of: "closed", to: "total" } },
      },
      {
        id: "days",
        label: "Days",
        description: "Days",
        source: "issues",
        format: "days",
        formula: {
          median: { daysBetween: ["created", "closed"], where: { state: "closed" } },
        },
      },
      {
        id: "labels",
        label: "Labels",
        description: "Labels",
        source: "issues",
        formula: { countBy: { field: "labels", top: 2 } },
      },
      {
        id: "weeks",
        label: "Weeks",
        description: "Weeks",
        source: "issues",
        formula: { perWeek: { field: "created" } },
      },
      {
        id: "open",
        label: "Open",
        description: "Open",
        source: "issues",
        formula: { rows: { where: { state: { not: "closed" } } } },
      },
    ],
    blocks: [{ kind: "stats", items: [{ metric: "total" }] }],
    ...extra,
  })
}

function read(text: string): Dashboard {
  const result = readDashboard(text)
  if (result.kind !== "read") throw new Error(result.problem)
  return result.dashboard
}

describe("a dashboard's numbers", () => {
  const evaluations = evaluate(read(small()))

  it("[DASHBOARD-001|test|numbers-from-rows] are each worked out from the one source's rows", () => {
    expect(resultOf(evaluations, { metric: "total" })).toBe("4")
    expect(resultOf(evaluations, { metric: "closed" })).toBe("3")
    expect(resultOf(evaluations, { metric: "share" })).toBe("75%")
    expect(resultOf(evaluations, { metric: "days" })).toBe("2 days")
    expect(resultOf(evaluations, { metric: "labels", part: "bug" })).toBe("2")
    expect(resultOf(evaluations, { metric: "weeks", part: "2026-12-07" })).toBe("2")
    expect(resultOf(evaluations, { metric: "open" })).toBe("1")
  })

  it("trace to the rows they counted, and a ratio to its two inputs", () => {
    expect(traceOf(evaluations, { metric: "closed" })?.rows).toEqual([0, 1, 3])
    const share = traceOf(evaluations, { metric: "share" })
    expect(share?.inputs.map((input) => [input.target.metric, input.result])).toEqual([
      ["closed", "3"],
      ["total", "4"],
    ])
    expect(traceOf(evaluations, { metric: "labels", part: "ci" })?.rows).toEqual([1])
  })

  it("show the code that matches what was counted", () => {
    const dashboard = read(small())
    const source = dashboard.sources[0]
    const metric = (id: string) => dashboard.metrics.find((item) => item.id === id)
    if (!source) throw new Error("no source")
    expect(formulaCode(metric("closed")!, source)).toBe(
      'issues\n  .filter((issue) =>\n    is(issue.state, "closed"))\n  .length',
    )
    expect(formulaCode(metric("labels")!, source, "bug")).toBe(
      'issues\n  .filter((issue) =>\n    keysOf(issue.labels).includes("bug"))\n  .length',
    )
    expect(formulaCode(metric("share")!, source)).toBe("divide(closed, total)")
  })

  it("keep only the top groups a countBy asks for, largest first", () => {
    const labels = evaluations.get("labels")?.value
    expect(labels?.kind === "groups" ? labels.parts.map((part) => part.key) : []).toEqual(
      ["bug", "ci"],
    )
  })

  it("start a week on Monday", () => {
    expect(weekOf("2026-12-13")).toBe("2026-12-07")
    expect(weekOf("2026-12-14")).toBe("2026-12-14")
  })

  it("[DASHBOARD-001|test|no-guessing] say a number that cannot be worked out instead of guessing one", () => {
    expect(formatValue(undefined, "percent")).toBe("–")
    const loop = evaluate(
      read(
        small({
          metrics: [
            {
              id: "a",
              label: "A",
              description: "A",
              source: "issues",
              formula: { ratio: { of: "b", to: "b" } },
            },
            {
              id: "b",
              label: "B",
              description: "B",
              source: "issues",
              formula: { ratio: { of: "a", to: "a" } },
            },
          ],
          blocks: [],
        }),
      ),
    )
    expect(traceOf(loop, { metric: "a" })?.problem).toMatch(
      /^Worked out from itself, in a loop of a and b$/,
    )
  })

  it("[DASHBOARD-001|test|no-guessing] names why a ratio or a median has no value", () => {
    const empty = evaluate(
      read(
        small({
          sources: [
            {
              id: "issues",
              name: "Issues",
              file: "issues.json",
              rows: [],
            },
          ],
          blocks: [],
        }),
      ),
    )
    expect(traceOf(empty, { metric: "share" })?.problem).toBe(
      "total is 0, so nothing can be divided by it",
    )
    expect(traceOf(empty, { metric: "days" })?.problem).toBe(
      "No row has both a created and a closed date",
    )
  })

  it("[DASHBOARD-001|test|no-guessing] does not read an impossible date as the next real one", () => {
    expect(weekOf("2026-02-30")).toBeUndefined()
    expect(weekOf("2026-03-04T10:00:00Z")).toBe("2026-03-02")
  })
})

describe("reading a dashboard file", () => {
  it("names what is wrong with a file it cannot read", () => {
    expect(readDashboard("nope")).toEqual({
      kind: "unreadable",
      problem: "The file is not JSON",
    })
    expect(
      readDashboard(small({ blocks: [{ kind: "bars", metric: "missing" }] })),
    ).toEqual({
      kind: "unreadable",
      problem: "A block shows a metric that is not here, missing",
    })
    expect(readDashboard(small({ format: "other" })).kind).toBe("unreadable")
    const issues = { id: "issues", name: "Issues", file: "issues.json", rows }
    expect(readDashboard(small({ sources: [issues, issues] }))).toEqual({
      kind: "unreadable",
      problem: "Two sources are called issues",
    })
  })

  it("[DASHBOARD-001|test|bounded-filters] filters by plain text only, so a filter cannot stall the window", () => {
    const filtered = (where: unknown) =>
      readDashboard(
        small({
          metrics: [
            {
              id: "total",
              label: "Issues",
              description: "All",
              source: "issues",
              formula: { count: { where: { title: where } } },
            },
          ],
          blocks: [],
        }),
      ).kind
    expect(filtered({ matches: "^(a+)+$" })).toBe("unreadable")
    expect(filtered({ contains: "" })).toBe("unreadable")
    expect(filtered({ contains: "(a+)+" })).toBe("read")
  })

  it("reads the sample and every number its blocks show can be traced", () => {
    const dashboard = read(sample)
    const evaluations = evaluate(dashboard)
    for (const metric of dashboard.metrics) {
      const trace = traceOf(evaluations, { metric: metric.id })
      expect(trace?.problem, metric.id).toBeUndefined()
      expect(trace?.code?.length, metric.id).toBeGreaterThan(0)
    }
  })
})
