import {
  ruleOf,
  type Cell,
  type Dashboard,
  type DashboardSource,
  type Match,
  type Metric,
  type MetricFormat,
  type Row,
  type Where,
} from "./dashboard"

export interface Part {
  readonly key: string
  readonly value: number
  readonly rows: readonly number[]
}

export type Value =
  | {
      readonly kind: "number"
      readonly value: number | undefined
      readonly rows: readonly number[]
      readonly inputs: readonly string[]
    }
  | {
      readonly kind: "groups"
      readonly parts: readonly Part[]
      readonly rows: readonly number[]
    }
  | {
      readonly kind: "series"
      readonly parts: readonly Part[]
      readonly rows: readonly number[]
      readonly busiest: string | undefined
      readonly latest: string | undefined
    }
  | { readonly kind: "rows"; readonly rows: readonly number[] }
  | { readonly kind: "problem"; readonly problem: string }

export interface Evaluation {
  readonly metric: Metric
  readonly source: DashboardSource
  readonly value: Value
}

export type Evaluations = ReadonlyMap<string, Evaluation>

export function is(
  cell: Cell | undefined,
  wanted: string | number | boolean | null,
): boolean {
  if (Array.isArray(cell)) return cell.some((item) => item === wanted)
  return (cell ?? null) === wanted
}

export function matchesPattern(cell: Cell | undefined, pattern: RegExp): boolean {
  return Array.isArray(cell)
    ? cell.some((item) => pattern.test(item))
    : pattern.test(cell === null || cell === undefined ? "" : String(cell))
}

export function patternOf(source: string): RegExp {
  return new RegExp(source, "i")
}

function matches(cell: Cell | undefined, match: Match): boolean {
  const rule = ruleOf(match)
  switch (rule.kind) {
    case "is":
      return is(cell, rule.value)
    case "any":
      return rule.values.some((wanted) => is(cell, wanted))
    case "not":
      return !is(cell, rule.value)
    case "matches":
      return matchesPattern(cell, patternOf(rule.pattern))
  }
}

export function rowsWhere(
  rows: readonly Row[],
  where: Where | undefined,
): readonly number[] {
  const tests = Object.entries(where ?? {})
  const kept: number[] = []
  rows.forEach((row, index) => {
    if (tests.every(([field, match]) => matches(row[field], match))) kept.push(index)
  })
  return kept
}

const day = 86_400_000

function dateOf(cell: Cell | undefined): number | undefined {
  if (typeof cell !== "string") return undefined
  const at = Date.parse(`${cell.slice(0, 10)}T00:00:00Z`)
  return Number.isFinite(at) ? at : undefined
}

export function weekOf(cell: Cell | undefined): string | undefined {
  const at = dateOf(cell)
  if (at === undefined) return undefined
  const weekday = (new Date(at).getUTCDay() + 6) % 7
  return new Date(at - weekday * day).toISOString().slice(0, 10)
}

export function daysBetween(
  from: Cell | undefined,
  until: Cell | undefined,
): number | undefined {
  const start = dateOf(from)
  const end = dateOf(until)
  return start === undefined || end === undefined
    ? undefined
    : Math.round((end - start) / day)
}

export function divide(
  top: number | undefined,
  bottom: number | undefined,
): number | undefined {
  return top === undefined || bottom === undefined || bottom === 0
    ? undefined
    : top / bottom
}

export function median(values: readonly number[]): number | undefined {
  if (values.length === 0) return undefined
  const sorted = [...values].sort((a, b) => a - b)
  const middle = Math.floor(sorted.length / 2)
  return sorted.length % 2 === 1
    ? sorted[middle]
    : ((sorted[middle - 1] ?? 0) + (sorted[middle] ?? 0)) / 2
}

function partsBy(
  rows: readonly Row[],
  kept: readonly number[],
  keysOf: (row: Row) => readonly string[],
): Part[] {
  const byKey = new Map<string, number[]>()
  for (const index of kept) {
    const row = rows[index]
    if (!row) continue
    for (const key of keysOf(row)) {
      const held = byKey.get(key)
      if (held) held.push(index)
      else byKey.set(key, [index])
    }
  }
  return [...byKey].map(([key, matched]) => ({
    key,
    value: matched.length,
    rows: matched,
  }))
}

function everyWeek(counted: readonly Part[]): Part[] {
  const byWeek = new Map(counted.map((part) => [part.key, part]))
  const weeks = [...byWeek.keys()].sort()
  const first = weeks[0]
  const last = weeks.at(-1)
  if (first === undefined || last === undefined) return []
  const filled: Part[] = []
  for (
    let at = Date.parse(`${first}T00:00:00Z`);
    at <= Date.parse(`${last}T00:00:00Z`);
    at += 7 * day
  ) {
    const key = new Date(at).toISOString().slice(0, 10)
    filled.push(byWeek.get(key) ?? { key, value: 0, rows: [] })
  }
  return filled
}

export function headlineOf(value: Value): number | undefined {
  switch (value.kind) {
    case "number":
      return value.value
    case "rows":
      return value.rows.length
    default:
      return undefined
  }
}

function byCount(a: Part, b: Part): number {
  return b.value - a.value || a.key.localeCompare(b.key)
}

function counted(keys: readonly string[]): Part[] {
  return partsBy(
    keys.map((key) => ({ key })),
    keys.map((_, index) => index),
    (row) => [String(row.key)],
  )
}

export function countBy(keys: readonly string[]): [string, number][] {
  return counted(keys)
    .sort(byCount)
    .map((part) => [part.key, part.value])
}

export function countByWeek(weeks: readonly (string | undefined)[]): [string, number][] {
  return everyWeek(counted(weeks.filter((week) => week !== undefined))).map((part) => [
    part.key,
    part.value,
  ])
}

export function keysOf(cell: Cell | undefined): readonly string[] {
  if (Array.isArray(cell)) return [...new Set(cell)]
  if (cell === null || cell === undefined) return []
  return [String(cell)]
}

function evaluateOne(
  metric: Metric,
  source: DashboardSource,
  lookup: (id: string, seen: ReadonlySet<string>) => Value,
  seen: ReadonlySet<string>,
): Value {
  const rows = source.rows
  const formula = metric.formula
  if ("count" in formula) {
    const kept = rowsWhere(rows, formula.count.where)
    return { kind: "number", value: kept.length, rows: kept, inputs: [] }
  }
  if ("ratio" in formula) {
    const { of, to } = formula.ratio
    const top = lookup(of, seen)
    const bottom = lookup(to, seen)
    if (top.kind === "problem") return top
    if (bottom.kind === "problem") return bottom
    if (top.kind !== "number" || bottom.kind !== "number")
      return {
        kind: "problem",
        problem: `${metric.id} divides metrics that are not numbers`,
      }
    return {
      kind: "number",
      value: divide(top.value, bottom.value),
      rows: top.rows,
      inputs: [of, to],
    }
  }
  if ("median" in formula) {
    const [from, until] = formula.median.daysBetween
    const kept: number[] = []
    const days: number[] = []
    for (const index of rowsWhere(rows, formula.median.where)) {
      const between = daysBetween(rows[index]?.[from], rows[index]?.[until])
      if (between === undefined) continue
      kept.push(index)
      days.push(between)
    }
    return { kind: "number", value: median(days), rows: kept, inputs: [] }
  }
  if ("countBy" in formula) {
    const { field, where, top } = formula.countBy
    const kept = rowsWhere(rows, where)
    const parts = partsBy(rows, kept, (row) => keysOf(row[field])).sort(byCount)
    return {
      kind: "groups",
      parts: top === undefined ? parts : parts.slice(0, top),
      rows: kept,
    }
  }
  if ("perWeek" in formula) {
    const { field, where } = formula.perWeek
    const kept = rowsWhere(rows, where)
    const counted = partsBy(rows, kept, (row) => {
      const week = weekOf(row[field])
      return week === undefined ? [] : [week]
    })
    const parts = everyWeek(counted)
    const busiest = parts.reduce<Part | undefined>(
      (best, part) => (best === undefined || part.value > best.value ? part : best),
      undefined,
    )
    return {
      kind: "series",
      parts,
      rows: kept,
      busiest: busiest?.key,
      latest: parts.at(-1)?.key,
    }
  }
  return { kind: "rows", rows: rowsWhere(rows, formula.rows.where) }
}

export const formulaHelpers = {
  is,
  matches: matchesPattern,
  keysOf,
  weekOf,
  daysBetween,
  median,
  countBy,
  countByWeek,
  divide,
} as const

export function evaluate(dashboard: Dashboard): Evaluations {
  const metrics = new Map(dashboard.metrics.map((metric) => [metric.id, metric]))
  const sources = new Map(dashboard.sources.map((source) => [source.id, source]))
  const done = new Map<string, Value>()
  const lookup = (id: string, seen: ReadonlySet<string>): Value => {
    const held = done.get(id)
    if (held) return held
    const metric = metrics.get(id)
    const source = metric ? sources.get(metric.source) : undefined
    if (!metric || !source)
      return { kind: "problem", problem: `There is no metric called ${id}` }
    if (seen.has(id))
      return { kind: "problem", problem: `${id} is worked out from itself` }
    const value = evaluateOne(metric, source, lookup, new Set([...seen, id]))
    done.set(id, value)
    return value
  }
  const evaluations = new Map<string, Evaluation>()
  for (const metric of dashboard.metrics) {
    const source = sources.get(metric.source)
    if (source)
      evaluations.set(metric.id, { metric, source, value: lookup(metric.id, new Set()) })
  }
  return evaluations
}

const whole = new Intl.NumberFormat("en", { maximumFractionDigits: 1 })

export function formatValue(value: number | undefined, format: MetricFormat): string {
  if (value === undefined) return "–"
  if (format === "percent") return `${Math.round(value * 100)}%`
  if (format === "days") return `${whole.format(value)} ${value === 1 ? "day" : "days"}`
  return whole.format(value)
}
