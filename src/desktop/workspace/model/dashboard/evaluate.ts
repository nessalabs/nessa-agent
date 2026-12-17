import {
  ruleOf,
  type Cell,
  inputsOf,
  type Dashboard,
  type DashboardSource,
  type Match,
  type Metric,
  type MetricFormat,
  type Row,
  type Where,
} from "./dashboard"
import { evaluationBudget as budget } from "./budget"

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
      readonly why?: string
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

export function contains(cell: Cell | undefined, wanted: string): boolean {
  const needle = wanted.toLowerCase()
  const holds = (value: string) => value.toLowerCase().includes(needle)
  return Array.isArray(cell)
    ? cell.some(holds)
    : holds(cell === null || cell === undefined ? "" : String(cell))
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
    case "contains":
      return contains(cell, rule.text)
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

const whole = new Intl.NumberFormat("en", { maximumFractionDigits: 1 })

const day = 86_400_000

function dateOf(cell: Cell | undefined): number | undefined {
  if (typeof cell !== "string") return undefined
  const date = cell.slice(0, 10)
  if (!/^\d{4}-\d{2}-\d{2}$/.test(date)) return undefined
  const at = Date.parse(`${date}T00:00:00Z`)
  return Number.isFinite(at) && new Date(at).toISOString().startsWith(date)
    ? at
    : undefined
}

export function weekOf(cell: Cell | undefined): string | undefined {
  const at = dateOf(cell)
  if (at === undefined) return undefined
  const weekday = (new Date(at).getUTCDay() + 6) % 7
  const monday = new Date(at - weekday * day).toISOString()
  return /^\d{4}-/.test(monday) ? monday.slice(0, 10) : undefined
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
  if (top === undefined || bottom === undefined || bottom === 0) return undefined
  const quotient = top / bottom
  return Number.isFinite(quotient) ? quotient : undefined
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

function everyWeek(counted: readonly Part[]): Part[] | { readonly weeks: number } {
  const byWeek = new Map(counted.map((part) => [part.key, part]))
  const weeks = [...byWeek.keys()].sort()
  const first = weeks[0]
  const last = weeks.at(-1)
  if (first === undefined || last === undefined) return []
  const start = Date.parse(`${first}T00:00:00Z`)
  const span = Math.round((Date.parse(`${last}T00:00:00Z`) - start) / (7 * day)) + 1
  if (span > budget.parts) return { weeks: span }
  const filled: Part[] = []
  for (let week = 0; week < span; week++) {
    const key = new Date(start + week * 7 * day).toISOString().slice(0, 10)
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

function topOf(parts: Part[], top: number | undefined): Part[] | undefined {
  if (top !== undefined) return parts.slice(0, top)
  return parts.length > budget.parts ? undefined : parts
}

export function countBy(
  keys: readonly string[],
  top?: number,
): [string, number][] | undefined {
  return topOf(counted(keys).sort(byCount), top)?.map((part) => [part.key, part.value])
}

export function countByWeek(
  weeks: readonly (string | undefined)[],
): [string, number][] | undefined {
  const filled = everyWeek(counted(weeks.filter((week) => week !== undefined)))
  return Array.isArray(filled) ? filled.map((part) => [part.key, part.value]) : undefined
}

export function keysOf(cell: Cell | undefined): readonly string[] {
  if (Array.isArray(cell)) return [...new Set(cell)]
  if (cell === null || cell === undefined) return []
  return [String(cell)]
}

function evaluateOne(
  metric: Metric,
  source: DashboardSource,
  input: (id: string) => Value | undefined,
): Value {
  const rows = source.rows
  const formula = metric.formula
  if ("count" in formula) {
    const kept = rowsWhere(rows, formula.count.where)
    return { kind: "number", value: kept.length, rows: kept, inputs: [] }
  }
  if ("ratio" in formula) {
    const { of, to } = formula.ratio
    const top = input(of)
    const bottom = input(to)
    for (const [id, value] of [
      [of, top],
      [to, bottom],
    ] as const) {
      if (value === undefined)
        return { kind: "problem", problem: `There is no metric called ${id}` }
      if (value.kind === "problem")
        return {
          kind: "problem",
          problem: `${id} cannot be worked out, so neither can this`,
        }
    }
    if (top?.kind !== "number" || bottom?.kind !== "number")
      return { kind: "problem", problem: "Divides metrics that are not numbers" }
    const quotient = divide(top.value, bottom.value)
    const value =
      quotient !== undefined && showable(quotient, metric.format) ? quotient : undefined
    const why =
      value !== undefined
        ? undefined
        : top.value === undefined || bottom.value === undefined
          ? `${top.value === undefined ? of : to} has no value to divide`
          : bottom.value === 0
            ? `${to} is 0, so nothing can be divided by it`
            : `${of} divided by ${to} is too large to show`
    return {
      kind: "number",
      value,
      rows: top.rows,
      inputs: [of, to],
      ...(why === undefined ? {} : { why }),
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
    const value = median(days)
    return {
      kind: "number",
      value,
      rows: kept,
      inputs: [],
      ...(value === undefined
        ? { why: `No row has both a ${from} and a ${until} date` }
        : {}),
    }
  }
  if ("countBy" in formula) {
    const { field, where, top } = formula.countBy
    const kept = rowsWhere(rows, where)
    const all = partsBy(rows, kept, (row) => keysOf(row[field])).sort(byCount)
    const parts = topOf(all, top)
    if (parts === undefined)
      return {
        kind: "problem",
        problem: `Has ${whole.format(all.length)} groups, more than the ${whole.format(budget.parts)} a chart can show; name a top`,
      }
    return { kind: "groups", parts, rows: kept }
  }
  if ("perWeek" in formula) {
    const { field, where } = formula.perWeek
    const kept = rowsWhere(rows, where)
    const counted = partsBy(rows, kept, (row) => {
      const week = weekOf(row[field])
      return week === undefined ? [] : [week]
    })
    const parts = everyWeek(counted)
    if (!Array.isArray(parts))
      return {
        kind: "problem",
        problem: `Spans ${whole.format(parts.weeks)} weeks, more than the ${whole.format(budget.parts)} a chart can show`,
      }
    if (parts.length === 0)
      return { kind: "problem", problem: `No row has a ${field} date` }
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
  contains,
  keysOf,
  weekOf,
  daysBetween,
  median,
  countBy,
  countByWeek,
  divide,
} as const

interface Worked {
  readonly value: Value
  readonly height: number
}

const listed = new Intl.ListFormat("en", { type: "conjunction" })

function loopProblem(members: readonly string[]): string {
  if (members.length === 1) return "Worked out from itself"
  const sorted = [...members].sort()
  const named =
    sorted.length <= 3
      ? sorted
      : [...sorted.slice(0, 2), `${whole.format(sorted.length - 2)} more`]
  return `Worked out from itself, in a loop of ${listed.format(named)}`
}

function loopsOf(metrics: ReadonlyMap<string, Metric>): readonly (readonly string[])[] {
  const index = new Map<string, number>()
  const low = new Map<string, number>()
  const held: string[] = []
  const holding = new Set<string>()
  const found: string[][] = []
  for (const root of metrics.keys()) {
    if (index.has(root)) continue
    const stack: { readonly id: string; next: number }[] = [{ id: root, next: 0 }]
    index.set(root, index.size)
    low.set(root, index.get(root) ?? 0)
    held.push(root)
    holding.add(root)
    for (let frame = stack.at(-1); frame; frame = stack.at(-1)) {
      const inputs = inputsOf(metrics.get(frame.id)).filter((input) => metrics.has(input))
      const input = inputs[frame.next]
      if (input !== undefined) {
        frame.next += 1
        if (!index.has(input)) {
          index.set(input, index.size)
          low.set(input, index.get(input) ?? 0)
          held.push(input)
          holding.add(input)
          stack.push({ id: input, next: 0 })
        } else if (holding.has(input))
          low.set(frame.id, Math.min(low.get(frame.id) ?? 0, index.get(input) ?? 0))
        continue
      }
      stack.pop()
      const parent = stack.at(-1)
      if (parent)
        low.set(parent.id, Math.min(low.get(parent.id) ?? 0, low.get(frame.id) ?? 0))
      if (low.get(frame.id) !== index.get(frame.id)) continue
      const group: string[] = []
      for (let member = held.pop(); member !== undefined; member = held.pop()) {
        holding.delete(member)
        group.push(member)
        if (member === frame.id) break
      }
      found.push(group)
    }
  }
  return found
}

export function evaluate(dashboard: Dashboard): Evaluations {
  const metrics = new Map(dashboard.metrics.map((metric) => [metric.id, metric]))
  const sources = new Map(dashboard.sources.map((source) => [source.id, source]))
  const done = new Map<string, Worked>()
  const problem = (text: string): Value => ({ kind: "problem", problem: text })
  for (const group of loopsOf(metrics)) {
    const [only] = group
    const looped =
      group.length > 1 ||
      (only !== undefined && inputsOf(metrics.get(only)).includes(only))
    for (const id of group) {
      const metric = metrics.get(id)
      const source = metric ? sources.get(metric.source) : undefined
      if (!metric || !source) {
        done.set(id, { value: problem("Reads a source that is not here"), height: 0 })
        continue
      }
      if (looped) {
        done.set(id, { value: problem(loopProblem(group)), height: 0 })
        continue
      }
      const inputs = inputsOf(metric).map((input) => done.get(input))
      const height =
        inputs.length === 0
          ? 0
          : 1 + Math.max(...inputs.map((input) => input?.height ?? 0))
      const value =
        height > budget.depth
          ? problem(`Worked out through more than ${budget.depth} other metrics`)
          : evaluateOne(metric, source, (input) => done.get(input)?.value)
      done.set(id, { value, height })
    }
  }
  const evaluations = new Map<string, Evaluation>()
  for (const metric of dashboard.metrics) {
    const source = sources.get(metric.source)
    const worked = done.get(metric.id)
    if (source && worked)
      evaluations.set(metric.id, { metric, source, value: worked.value })
  }
  return evaluations
}

export const noValue = "–"

export function shownAs(value: number, format: MetricFormat): number {
  return format === "percent" ? value * 100 : value
}

export function showable(value: number, format: MetricFormat): boolean {
  const shown = shownAs(value, format)
  return Number.isFinite(shown) && Math.abs(shown) < budget.largest
}

export function formatValue(value: number | undefined, format: MetricFormat): string {
  if (value === undefined || !showable(value, format)) return noValue
  if (format === "percent") return `${whole.format(Math.round(shownAs(value, format)))}%`
  if (format === "days") return `${whole.format(value)} ${value === 1 ? "day" : "days"}`
  return whole.format(value)
}
