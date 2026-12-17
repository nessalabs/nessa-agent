import { describe, expect, it } from "vitest"
import { evaluationBudget } from "./budget"
import {
  readDashboard,
  type Dashboard,
  type DashboardSource,
  type Metric,
  type MetricFormat,
} from "./dashboard"
import { countBy, countByWeek, evaluate, divide, weekOf, type Value } from "./evaluate"
import { resultOf, traceOf } from "./trace"

const { parts, depth, nesting, largest } = evaluationBudget
const counted = new Intl.NumberFormat("en")

const source: DashboardSource = {
  id: "items",
  name: "Items",
  file: "items.json",
  rows: [
    { size: 2, opened: "2026-01-05" },
    { size: 3, opened: null },
  ],
}

function dashboardOf(metrics: readonly Metric[], rows = source.rows): Dashboard {
  return { title: "Budget", sources: [{ ...source, rows }], metrics, blocks: [] }
}

function count(id: string, where?: Record<string, number>): Metric {
  return {
    id,
    label: id,
    description: id,
    source: "items",
    format: "number",
    formula: { count: where === undefined ? {} : { where } },
  }
}

function ratio(
  id: string,
  of: string,
  to: string,
  format: MetricFormat = "number",
): Metric {
  return {
    id,
    label: id,
    description: id,
    source: "items",
    format,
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

function squares(format: MetricFormat): Metric[] {
  return [
    count("total"),
    count("one", { size: 2 }),
    ratio("half", "one", "total"),
    ratio("s0", "total", "half", format),
    ...Array.from({ length: 6 }, (_, index) => [
      ratio(`i${index}`, "half", `s${index}`),
      ratio(`s${index + 1}`, `s${index}`, `i${index}`, format),
    ]).flat(),
  ]
}

describe("a chart's parts", () => {
  it("[DASHBOARD-007|test|week-budget] refuses a trend that spans more weeks than the budget, without filling them", () => {
    const wide = dashboardOf(
      [
        {
          id: "weeks",
          label: "Weeks",
          description: "Weeks",
          source: "items",
          format: "number",
          formula: { perWeek: { field: "opened" } },
        },
      ],
      [{ opened: "0001-01-01" }, { opened: "9999-12-31" }],
    )
    const started = performance.now()
    const evaluations = evaluate(wide)
    expect(performance.now() - started).toBeLessThan(250)
    expect(traceOf(evaluations, { metric: "weeks" })?.problem).toMatch(
      new RegExp(
        `^Spans [\\d,]+ weeks, more than the ${counted.format(parts)} a chart can show$`,
      ),
    )
    expect(resultOf(evaluations, { metric: "weeks" })).toBe("–")
    expect(countByWeek(["0001-01-01", "9999-12-27"])).toBeUndefined()
  })

  it("[DASHBOARD-007|test|week-budget] keeps a trend exactly at the budget", () => {
    const start = Date.parse("2000-01-03T00:00:00Z")
    const last = new Date(start + (parts - 1) * 7 * 86_400_000)
    expect(countByWeek(["2000-01-03", last.toISOString().slice(0, 10)])?.length).toBe(
      parts,
    )
  })

  it("[DASHBOARD-007|test|week-budget] says why a trend with no dated row has no line", () => {
    const empty = evaluate(
      dashboardOf([
        {
          id: "weeks",
          label: "Weeks",
          description: "Weeks",
          source: "items",
          format: "number",
          formula: { perWeek: { field: "missing" } },
        },
      ]),
    )
    expect(traceOf(empty, { metric: "weeks" })?.problem).toBe("No row has a missing date")
  })

  it("[DASHBOARD-007|test|week-budget] refuses more groups than the budget unless the chart names a top, in the page and the shown code alike", () => {
    const rows = Array.from({ length: parts + 1 }, (_, index) => ({ key: `k${index}` }))
    const groups = (top?: number): Metric => ({
      id: "groups",
      label: "Groups",
      description: "Groups",
      source: "items",
      format: "number",
      formula: { countBy: { field: "key", ...(top === undefined ? {} : { top }) } },
    })
    const all = evaluate(dashboardOf([groups()], rows))
    expect(traceOf(all, { metric: "groups" })?.problem).toBe(
      `Has ${counted.format(parts + 1)} groups, more than the ${counted.format(parts)} a chart can show; name a top`,
    )
    const keys = rows.map((row) => row.key)
    expect(countBy(keys)).toBeUndefined()
    expect(countBy(keys, 5)?.length).toBe(5)
    const top = evaluate(dashboardOf([groups(5)], rows))
    expect(traceOf(top, { metric: "groups" })?.parts?.length).toBe(5)
    expect(readDashboard(file({ metrics: [groups(parts + 1)] })).kind).toBe("unreadable")
  })

  it("[DASHBOARD-007|test|week-budget] gives no week that is not a plain four-digit date", () => {
    expect(weekOf("0000-01-01")).toBeUndefined()
    expect(weekOf("0000-01-03")).toBe("0000-01-03")
    expect(weekOf("0001-01-03")).toBe("0001-01-01")
  })
})

describe("a metric worked out through others", () => {
  it("[DASHBOARD-007|test|depth-budget] stops past the depth budget with a reason instead of overflowing the stack", () => {
    const evaluations = evaluate(dashboardOf(chain(50_000)))
    const reason = `Worked out through more than ${depth} other metrics`
    expect(traceOf(evaluations, { metric: `m${depth}` })?.problem).toBeUndefined()
    expect(traceOf(evaluations, { metric: `m${depth + 1}` })?.problem).toBe(reason)
    expect(traceOf(evaluations, { metric: `m${depth + 2}` })?.problem).toBe(reason)
    expect(
      traceOf(evaluations, { metric: `m${depth + 2}` })?.inputs.map(
        (input) => input.target.metric,
      ),
    ).toEqual([`m${depth + 1}`, "m0"])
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
          "Worked out from itself, in a loop of a, b, and c",
        )
      expect(traceOf(evaluations, { metric: "d" })?.problem).toBe(
        "b cannot be worked out, so neither can this",
      )
    }
  })

  it("[DASHBOARD-007|test|depth-budget] names a loop of 50,000 metrics once for all of them", () => {
    const size = 50_000
    const id = (at: number): string => `m${String(at).padStart(5, "0")}`
    const metrics = Array.from({ length: size }, (_, at) =>
      ratio(id(at), id((at + 1) % size), id((at + 1) % size)),
    )
    const evaluations = evaluate(dashboardOf(metrics))
    const named = `Worked out from itself, in a loop of m00000, m00001, and ${counted.format(size - 2)} more`
    expect(traceOf(evaluations, { metric: id(0) })?.problem).toBe(named)
    expect(traceOf(evaluations, { metric: id(size - 1) })?.problem).toBe(named)
  })

  it("[DASHBOARD-007|test|depth-budget] refuses a ratio of a metric that is not there", () => {
    expect(
      readDashboard(file({ metrics: [count("total"), ratio("r", "nowhere", "total")] })),
    ).toEqual({
      kind: "unreadable",
      problem: "r divides a metric that is not here, nowhere",
    })
  })

  it("[DASHBOARD-007|test|depth-budget] refuses blocks nested past the nesting budget", () => {
    const nested = (levels: number): string =>
      file({ blocks: ["BLOCK"] }).replace(
        '"BLOCK"',
        `${'{"kind":"split","items":['.repeat(levels)}{"kind":"bars","metric":"total"}${"]}".repeat(levels)}`,
      )
    const groups = (text: string) =>
      text.replace('"formula":{"count":{}}', '"formula":{"countBy":{"field":"size"}}')
    expect(readDashboard(groups(nested(nesting))).kind).toBe("read")
    expect(readDashboard(groups(nested(nesting + 1)))).toEqual({
      kind: "unreadable",
      problem: expect.stringMatching(
        new RegExp(`nests more than ${nesting} splits deep`),
      ),
    })
    expect(readDashboard(groups(nested(100_000))).kind).toBe("unreadable")
  })

  it("[DASHBOARD-007|test|depth-budget] refuses a meter, a format or a donut that does not fit its metric", () => {
    const groups = { ...count("labels"), formula: { countBy: { field: "size" } } }
    expect(readDashboard(file({ metrics: [{ ...groups, format: "percent" }] }))).toEqual({
      kind: "unreadable",
      problem: "labels is shown as percent, but it gives groups, not a number",
    })
    const share = { ...count("share"), format: "percent", formula: { rows: {} } }
    expect(readDashboard(file({ metrics: [share] })).kind).toBe("unreadable")
    expect(
      readDashboard(
        file({
          blocks: [{ kind: "donut", title: "Twice", metrics: ["total", "total"] }],
        }),
      ),
    ).toEqual({ kind: "unreadable", problem: "blocks[0].metrics names a metric twice" })
  })

  it("[DASHBOARD-007|test|depth-budget] refuses a chart block over a metric it cannot draw", () => {
    expect(readDashboard(file({ blocks: [{ kind: "table", metric: "total" }] }))).toEqual(
      {
        kind: "unreadable",
        problem: "A table block shows total, which gives a number, not rows",
      },
    )
    expect(
      readDashboard(file({ blocks: [{ kind: "trend", metric: "total" }] })).kind,
    ).toBe("unreadable")
  })
})

describe("numbers that are not finite or too large to show", () => {
  it("[DASHBOARD-007|test|finite-only] refuses a row or a filter number JSON reads as Infinity", () => {
    expect(readDashboard(file({}).replace('"size":2', '"size":1e400')).kind).toBe(
      "unreadable",
    )
    const filtered = file({ metrics: [count("total", { size: 7 })] })
    for (const match of ["1e400", "-1e400", '{"not":1e400}', "[2,1e400]"])
      expect(readDashboard(filtered.replace('"size":7', `"size":${match}`)).kind).toBe(
        "unreadable",
      )
  })

  for (const format of ["number", "percent"] as const)
    it(`[DASHBOARD-007|test|finite-only] gives a ${format} ratio too large to show no value, and says why`, () => {
      const evaluations = evaluate(dashboardOf(squares(format)))
      expect(resultOf(evaluations, { metric: "s3" })).toMatch(
        format === "percent" ? /^[\d,]+%$/ : /^[\d,]+$/,
      )
      expect(traceOf(evaluations, { metric: "s4" })?.problem).toBe(
        "s3 divided by i3 is too large to show",
      )
      expect(resultOf(evaluations, { metric: "s4" })).toBe("–")
      expect(traceOf(evaluations, { metric: "s5" })?.problem).toBe(
        "s4 has no value to divide",
      )
      expect(divide(largest, 1)).toBeUndefined()
      expect(divide(largest - 1, 1)).toBe(largest - 1)
    })
})

type Shape = "count" | "rows" | "deep" | readonly [number, number]

const names = ["a", "b", "c"] as const
const deepAt = depth - 1

function shapes(): Shape[][] {
  const one: Shape[] = ["count", "rows", "deep"]
  for (let of = 0; of < names.length; of++)
    for (let to = 0; to < names.length; to++) one.push([of, to])
  let all: Shape[][] = [[]]
  for (const _ of names)
    all = all.flatMap((prefix) => one.map((shape) => [...prefix, shape]))
  return all
}

function idOf(index: number): string {
  return names[index] ?? "m0"
}

function metricsOf(graph: readonly Shape[]): Metric[] {
  return graph.map((shape, index) =>
    shape === "count"
      ? count(idOf(index))
      : shape === "rows"
        ? { ...count(idOf(index)), formula: { rows: {} } }
        : shape === "deep"
          ? ratio(idOf(index), `m${deepAt}`, "m0")
          : ratio(idOf(index), idOf(shape[0]), idOf(shape[1])),
  )
}

function expected(graph: readonly Shape[]): ("problem" | number)[] {
  const height = (index: number, path: readonly number[]): number | "problem" => {
    if (path.includes(index)) return "problem"
    const shape = graph[index]
    if (shape === undefined) throw new Error(`no shape at ${index}`)
    if (shape === "count" || shape === "rows") return 0
    if (shape === "deep") return deepAt + 1
    const below = shape.map((input) => height(input, [...path, index]))
    if (below.includes("problem")) return "problem"
    const own = 1 + Math.max(...(below as number[]))
    return own > depth ? "problem" : own
  }
  return graph.map((_, index) => height(index, []))
}

function shownOf(value: Value | undefined): number | undefined | string {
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
  it("[DASHBOARD-007|test|every-metric-graph] gives each metric the same value or reason by its own inputs, in every file order", () => {
    const all = shapes()
    expect(all.length).toBe(12 ** 3)
    const base = chain(deepAt)
    for (const graph of all) {
      const metrics = metricsOf(graph)
      const want = expected(graph)
      let first: (string | number | undefined)[] | undefined
      for (const order of orders(names.length)) {
        const shuffled = order
          .map((index) => metrics[index])
          .filter((m) => m !== undefined)
        const evaluations = evaluate(dashboardOf([...shuffled, ...base]))
        const got = names.map((id) => shownOf(evaluations.get(id)?.value))
        const where = JSON.stringify({ graph, order })
        expect(
          got.map((each) =>
            typeof each === "string" && each.startsWith("problem") ? "problem" : "value",
          ),
          where,
        ).toEqual(want.map((each) => (each === "problem" ? "problem" : "value")))
        first ??= got
        expect(got, where).toEqual(first)
      }
    }
  })
})
