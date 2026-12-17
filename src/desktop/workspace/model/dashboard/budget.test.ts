import { describe, expect, it } from "vitest"
import { evaluationBudget } from "./budget"
import {
  readDashboard,
  type Dashboard,
  type DashboardSource,
  type Metric,
} from "./dashboard"
import { countByWeek, evaluate, formatValue, weekOf, type Value } from "./evaluate"
import { resultOf, traceOf } from "./trace"

const source: DashboardSource = {
  id: "items",
  name: "Items",
  file: "items.json",
  rows: [
    { size: 2, opened: "2026-01-05" },
    { size: 3, opened: null },
  ],
}

function dashboardOf(metrics: readonly Metric[]): Dashboard {
  return { title: "Budget", sources: [source], metrics, blocks: [] }
}

function count(id: string): Metric {
  return {
    id,
    label: id,
    description: id,
    source: "items",
    format: "number",
    formula: { count: {} },
  }
}

function ratio(id: string, of: string, to: string): Metric {
  return {
    id,
    label: id,
    description: id,
    source: "items",
    format: "number",
    formula: { ratio: { of, to } },
  }
}

function file(extra: Record<string, unknown>): string {
  return JSON.stringify({
    format: "nessa.dashboard/1",
    title: "Budget",
    sources: [source],
    metrics: [count("total")],
    blocks: [],
    ...extra,
  })
}

function chain(length: number): Metric[] {
  return [
    count("m0"),
    ...Array.from({ length }, (_, index) => ratio(`m${index + 1}`, `m${index}`, "m0")),
  ]
}

describe("a trend's weeks", () => {
  it("[DASHBOARD-007|test|week-budget] refuses a trend that spans more weeks than the budget, without filling them", () => {
    const wide = dashboardOf([
      {
        id: "weeks",
        label: "Weeks",
        description: "Weeks",
        source: "items",
        format: "number",
        formula: { perWeek: { field: "opened" } },
      },
    ])
    const rows = [{ opened: "0001-01-01" }, { opened: "9999-12-31" }]
    const started = performance.now()
    const evaluations = evaluate({ ...wide, sources: [{ ...source, rows }] })
    expect(performance.now() - started).toBeLessThan(250)
    const trace = traceOf(evaluations, { metric: "weeks" })
    expect(trace?.problem).toMatch(
      /^Spans [\d,]+ weeks, more than the 1,000 a chart can show$/,
    )
    expect(resultOf(evaluations, { metric: "weeks" })).toBe("–")
    expect(countByWeek(["0001-01-01", "9999-12-27"])).toBeUndefined()
  })

  it("[DASHBOARD-007|test|week-budget] keeps a trend exactly at the budget", () => {
    const start = Date.parse("2000-01-03T00:00:00Z")
    const last = new Date(start + (evaluationBudget.parts - 1) * 7 * 86_400_000)
    const weeks = ["2000-01-03", last.toISOString().slice(0, 10)]
    expect(countByWeek(weeks)?.length).toBe(evaluationBudget.parts)
  })
})

describe("a metric worked out through others", () => {
  it("[DASHBOARD-007|test|depth-budget] stops past the depth budget with a reason instead of overflowing the stack", () => {
    const evaluations = evaluate(dashboardOf(chain(50_000)))
    expect(traceOf(evaluations, { metric: `m${evaluationBudget.depth}` })?.problem).toBe(
      undefined,
    )
    expect(
      traceOf(evaluations, { metric: `m${evaluationBudget.depth + 1}` })?.problem,
    ).toBe(`Worked out through more than ${evaluationBudget.depth} other metrics`)
    expect(
      traceOf(evaluations, { metric: `m${evaluationBudget.depth + 2}` })?.problem,
    ).toBe(`Worked out through more than ${evaluationBudget.depth} other metrics`)
    expect(
      traceOf(evaluations, { metric: `m${evaluationBudget.depth + 2}` })?.inputs.map(
        (input) => input.target.metric,
      ),
    ).toEqual([`m${evaluationBudget.depth + 1}`, "m0"])
    expect(evaluations.get("m50000")?.value.kind).toBe("problem")
  })

  it("[DASHBOARD-007|test|depth-budget] names a whole loop the same way in every file order", () => {
    const loop = [ratio("c", "a", "a"), ratio("a", "b", "b"), ratio("b", "c", "c")]
    const after = ratio("d", "b", "b")
    for (const metrics of [
      [...loop, after],
      [after, ...[...loop].reverse()],
    ]) {
      const evaluations = evaluate(dashboardOf(metrics))
      for (const id of ["a", "b", "c"])
        expect(traceOf(evaluations, { metric: id })?.problem).toBe(
          "a, b, and c are worked out from each other",
        )
      expect(traceOf(evaluations, { metric: "d" })?.problem).toBe(
        "b cannot be worked out, so neither can this",
      )
    }
  })

  it("[DASHBOARD-007|test|depth-budget] refuses blocks nested past the depth budget", () => {
    const nested = (depth: number): string =>
      file({ blocks: ["BLOCK"] }).replace(
        '"BLOCK"',
        `${'{"kind":"split","items":['.repeat(depth)}{"kind":"bars","metric":"total"}${"]}".repeat(depth)}`,
      )
    expect(readDashboard(nested(evaluationBudget.depth)).kind).toBe("read")
    expect(readDashboard(nested(evaluationBudget.depth + 1))).toEqual({
      kind: "unreadable",
      problem: expect.stringMatching(/nests more than 32 splits deep/),
    })
    expect(readDashboard(nested(100_000)).kind).toBe("unreadable")
  })
})

describe("a chart's groups", () => {
  it("[DASHBOARD-007|test|week-budget] refuses more groups than the budget unless the chart names a top", () => {
    const rows = Array.from({ length: evaluationBudget.parts + 1 }, (_, index) => ({
      key: `k${index}`,
    }))
    const groups = (top?: number): Metric => ({
      id: "groups",
      label: "Groups",
      description: "Groups",
      source: "items",
      format: "number",
      formula: { countBy: { field: "key", ...(top === undefined ? {} : { top }) } },
    })
    const many = { ...source, rows }
    const all = evaluate({ ...dashboardOf([groups()]), sources: [many] })
    expect(traceOf(all, { metric: "groups" })?.problem).toBe(
      "Has 1,001 groups, more than the 1,000 a chart can show; name a top",
    )
    const top = evaluate({ ...dashboardOf([groups(5)]), sources: [many] })
    expect(traceOf(top, { metric: "groups" })?.parts?.length).toBe(5)
    const tooMany = file({
      metrics: [{ ...groups(evaluationBudget.parts + 1), source: "items" }],
    })
    expect(readDashboard(tooMany).kind).toBe("unreadable")
  })

  it("[DASHBOARD-007|test|week-budget] gives no week that is not a plain four-digit date", () => {
    expect(weekOf("0000-01-01")).toBeUndefined()
    expect(weekOf("0000-01-03")).toBe("0000-01-03")
    expect(weekOf("0001-01-03")).toBe("0001-01-01")
  })
})

describe("numbers that are not finite", () => {
  it("[DASHBOARD-007|test|finite-only] refuses a row or a filter number JSON reads as Infinity", () => {
    const huge = (text: string) => text.replace('"size":2', '"size":1e400')
    expect(readDashboard(huge(file({}))).kind).toBe("unreadable")
    const filtered = file({
      metrics: [
        {
          ...count("total"),
          formula: { count: { where: { size: 7 } } },
        },
      ],
    })
    for (const match of ["1e400", "-1e400", '{"not":1e400}', "[2,1e400]"])
      expect(readDashboard(filtered.replace('"size":7', `"size":${match}`)).kind).toBe(
        "unreadable",
      )
  })

  it("[DASHBOARD-007|test|finite-only] gives a ratio too large to show no value, and says why", () => {
    const steps = 1_100
    const evaluations = evaluate(
      dashboardOf([
        count("total"),
        { ...count("one"), formula: { count: { where: { size: 2 } } } },
        ratio("half", "one", "total"),
        ...Array.from({ length: steps }, (_, index) =>
          ratio(`up${index + 1}`, index === 0 ? "total" : `up${index}`, "half"),
        ),
      ]),
      { ...evaluationBudget, depth: steps + 1 },
    )
    const values = [...evaluations.values()].map((each) => each.value)
    for (const value of values)
      if (value.kind === "number" && value.value !== undefined)
        expect(Number.isFinite(value.value)).toBe(true)
    const first = [...evaluations.keys()].find(
      (id) => traceOf(evaluations, { metric: id })?.problem !== undefined,
    )
    expect(first).toBe("up1023")
    expect(traceOf(evaluations, { metric: "up1023" })?.problem).toBe(
      "up1022 divided by half is too large to show",
    )
    expect(resultOf(evaluations, { metric: "up1023" })).toBe("–")
  })

  it("[DASHBOARD-007|test|finite-only] gives a percent too large to show no value, and says why", () => {
    const steps = 1_100
    const percent = evaluate(
      dashboardOf([
        count("total"),
        { ...count("one"), formula: { count: { where: { size: 2 } } } },
        ratio("half", "one", "total"),
        ...Array.from({ length: steps }, (_, index) => ({
          ...ratio(`up${index + 1}`, index === 0 ? "total" : `up${index}`, "half"),
          format: "percent" as const,
        })),
      ]),
      { ...evaluationBudget, depth: steps + 1 },
    )
    expect(traceOf(percent, { metric: "up1016" })?.problem).toBeUndefined()
    expect(resultOf(percent, { metric: "up1016" })).toMatch(/^[\d,]+%$/)
    expect(traceOf(percent, { metric: "up1017" })?.problem).toBe(
      "up1016 divided by half is too large to show",
    )
    expect(formatValue(1e307, "percent")).toBe("–")
  })
})

type Shape = "count" | readonly [number, number]

const names = ["a", "b", "c"] as const
const missing = names.length

function shapes(): Shape[][] {
  const one: Shape[] = ["count"]
  for (let of = 0; of <= missing; of++)
    for (let to = 0; to <= missing; to++) one.push([of, to])
  let all: Shape[][] = [[]]
  for (const _ of names)
    all = all.flatMap((prefix) => one.map((shape) => [...prefix, shape]))
  return all
}

function idOf(index: number): string {
  return names[index] ?? "nowhere"
}

function metricsOf(graph: readonly Shape[]): Metric[] {
  return graph.map((shape, index) =>
    shape === "count"
      ? count(idOf(index))
      : ratio(idOf(index), idOf(shape[0]), idOf(shape[1])),
  )
}

function expected(graph: readonly Shape[], depth: number): ("problem" | number)[] {
  const height = (index: number, path: readonly number[]): number | "problem" => {
    if (index === missing || path.includes(index)) return "problem"
    const shape = graph[index]
    if (shape === undefined) return "problem"
    if (shape === "count") return 0
    const below = shape.map((input) => height(input, [...path, index]))
    if (below.includes("problem")) return "problem"
    const own = 1 + Math.max(...(below as number[]))
    return own > depth ? "problem" : own
  }
  return graph.map((_, index) => height(index, []))
}

function shownOf(value: Value | undefined): "problem" | number | undefined | string {
  if (!value) return "absent"
  if (value.kind === "problem") return `problem: ${value.problem}`
  return value.kind === "number" ? value.value : value.kind
}

function orders(length: number): number[][] {
  if (length === 0) return [[]]
  return orders(length - 1).flatMap((order) =>
    Array.from({ length }, (_, at) => [
      ...order.slice(0, at),
      length - 1,
      ...order.slice(at),
    ]),
  )
}

describe("every graph of three metrics", () => {
  it("[DASHBOARD-007|test|every-metric-graph] gives each metric a value or a problem by its own inputs, in every file order", () => {
    const all = shapes()
    expect(all.length).toBe(17 ** 3)
    for (const depth of [0, 1, 2]) {
      const budget = { ...evaluationBudget, depth }
      for (const graph of all) {
        const metrics = metricsOf(graph)
        const want = expected(graph, depth)
        let first: (string | number | undefined)[] | undefined
        for (const order of orders(names.length)) {
          const shuffled = order
            .map((index) => metrics[index])
            .filter((m) => m !== undefined)
          const evaluations = evaluate(dashboardOf(shuffled), budget)
          const got = names.map((id) => shownOf(evaluations.get(id)?.value))
          const where = JSON.stringify({ graph, depth, order })
          expect(
            got.map((each) =>
              typeof each === "string" && each.startsWith("problem")
                ? "problem"
                : "value",
            ),
            where,
          ).toEqual(want.map((each) => (each === "problem" ? "problem" : "value")))
          first ??= got
          expect(got, where).toEqual(first)
        }
      }
    }
  })
})
