import {
  ruleOf,
  type DashboardSource,
  type Formula,
  type Match,
  type Metric,
  type Scalar,
  type Where,
} from "./dashboard"
import { formatValue, headlineOf, type Evaluations, type Part, type Value } from "./evaluate"

export interface TraceTarget {
  readonly metric: string
  readonly part?: string
}

export function sameTarget(a: TraceTarget, b: TraceTarget): boolean {
  return a.metric === b.metric && a.part === b.part
}

export interface TraceInput {
  readonly target: TraceTarget
  readonly label: string
  readonly result: string
}

export interface Trace {
  readonly target: TraceTarget
  readonly label: string
  readonly description: string
  readonly result: string
  readonly parts?: readonly { readonly key: string; readonly result: string }[]
  readonly code: string
  readonly source: DashboardSource
  readonly rows: readonly number[]
  readonly inputs: readonly TraceInput[]
  readonly problem?: string
}

type FieldShape = "list" | "number" | "scalar" | "mixed"

function shapeOf(source: DashboardSource, field: string): FieldShape {
  const cells = source.rows.map((row) => row[field]).filter((cell) => cell !== undefined && cell !== null)
  if (cells.length > 0 && cells.every(Array.isArray)) return "list"
  if (cells.some(Array.isArray)) return "mixed"
  if (cells.length > 0 && cells.every((cell) => typeof cell === "number")) return "number"
  return "scalar"
}

function sourceName(source: DashboardSource): string {
  return source.id.replace(/[^A-Za-z0-9_]/g, "_")
}

function rowName(source: DashboardSource): string {
  const id = sourceName(source)
  return id.endsWith("s") && id.length > 1 ? id.slice(0, -1) : "row"
}

function literal(value: Scalar): string {
  return JSON.stringify(value)
}

function isTest(read: string, shape: FieldShape, value: Scalar): string {
  if (shape === "list") return `${read}.includes(${literal(value)})`
  if (shape === "mixed") return `has(${read}, ${literal(value)})`
  return value === null ? `${read} == null` : `${read} === ${literal(value)}`
}

function test(source: DashboardSource, item: string, field: string, match: Match): string {
  const read = `${item}.${field}`
  const shape = shapeOf(source, field)
  const rule = ruleOf(match)
  switch (rule.kind) {
    case "is":
      return isTest(read, shape, rule.value)
    case "any":
      return `(${rule.values.map((value) => isTest(read, shape, value)).join(" || ")})`
    case "not":
      return `!(${isTest(read, shape, rule.value)})`
    case "matches": {
      const pattern = new RegExp(rule.pattern, "i").toString()
      return shape === "list"
        ? `${read}.some((value) => ${pattern}.test(value))`
        : `${pattern}.test(${read} ?? "")`
    }
  }
}

function partValue(source: DashboardSource, field: string, key: string): Scalar {
  return shapeOf(source, field) === "number" ? Number(key) : key
}

function filtered(source: DashboardSource, tests: readonly string[]): string {
  const item = rowName(source)
  const list = sourceName(source)
  if (tests.length === 0) return list
  return [`${list}`, `  .filter((${item}) =>`, `    ${tests.join(" &&\n    ")})`].join("\n")
}

function testsOf(source: DashboardSource, where: Where | undefined): string[] {
  const item = rowName(source)
  return Object.entries(where ?? {}).map(([field, match]) => test(source, item, field, match))
}

function indented(code: string, by: string): string {
  return code.split("\n").join(`\n${by}`)
}

export function formulaCode(metric: Metric, source: DashboardSource, part?: string): string {
  const formula: Formula = metric.formula
  const item = rowName(source)
  if ("count" in formula) return `${filtered(source, testsOf(source, formula.count.where))}\n  .length`
  if ("ratio" in formula) {
    const { of, to } = formula.ratio
    return metric.format === "percent" ? `Math.round((${of} / ${to}) * 100)` : `${of} / ${to}`
  }
  if ("median" in formula) {
    const [from, until] = formula.median.daysBetween
    const tests = [
      ...testsOf(source, formula.median.where),
      `${item}.${from} != null`,
      `${item}.${until} != null`,
    ]
    return [
      "median(",
      `  ${indented(filtered(source, tests), "  ")}`,
      `    .map((${item}) =>`,
      `      daysBetween(${item}.${from}, ${item}.${until})),`,
      ")",
    ].join("\n")
  }
  if ("countBy" in formula) {
    const { field, where, top } = formula.countBy
    const tests = testsOf(source, where)
    if (part !== undefined)
      return `${filtered(source, [
        ...tests,
        isTest(`${item}.${field}`, shapeOf(source, field), partValue(source, field, part)),
      ])}\n  .length`
    const spread = shapeOf(source, field) === "scalar" || shapeOf(source, field) === "number" ? "map" : "flatMap"
    return [
      "countBy(",
      `  ${indented(filtered(source, tests), "  ")}`,
      `    .${spread}((${item}) => ${item}.${field}),`,
      `)${top === undefined ? "" : `\n  .slice(0, ${top})`}`,
    ].join("\n")
  }
  if ("perWeek" in formula) {
    const { field, where } = formula.perWeek
    const tests = testsOf(source, where)
    if (part !== undefined)
      return `${filtered(source, [...tests, `weekOf(${item}.${field}) === ${literal(part)}`])}\n  .length`
    return [
      "countByWeek(",
      `  ${indented(filtered(source, tests), "  ")}`,
      `    .map((${item}) => weekOf(${item}.${field})),`,
      ")",
    ].join("\n")
  }
  return `${filtered(source, testsOf(source, formula.rows.where))}\n  .length`
}

function partsOf(value: Value): readonly Part[] {
  return value.kind === "groups" || value.kind === "series" ? value.parts : []
}

function wholeResult(value: Value, metric: Metric): string | undefined {
  if (value.kind === "groups") return `${value.parts.length} ${value.parts.length === 1 ? "group" : "groups"}`
  if (value.kind === "series") return `${value.parts.length} ${value.parts.length === 1 ? "week" : "weeks"}`
  if (value.kind === "problem") return undefined
  return formatValue(headlineOf(value), metric.format)
}

export function resultOf(evaluations: Evaluations, target: TraceTarget): string | undefined {
  const evaluation = evaluations.get(target.metric)
  if (!evaluation) return undefined
  const { value, metric } = evaluation
  if (target.part === undefined) return wholeResult(value, metric)
  const part = partsOf(value).find((each) => each.key === target.part)
  return part ? formatValue(part.value, "number") : undefined
}

export function traceOf(evaluations: Evaluations, target: TraceTarget): Trace | undefined {
  const evaluation = evaluations.get(target.metric)
  if (!evaluation) return undefined
  const { metric, source, value } = evaluation
  const base = {
    target,
    source,
    label: metric.label,
    description: metric.description,
    code: formulaCode(metric, source, target.part),
  }
  if (value.kind === "problem")
    return target.part === undefined
      ? { ...base, result: "–", rows: [], inputs: [], problem: value.problem }
      : undefined
  const result = resultOf(evaluations, target)
  if (result === undefined) return undefined
  const input = (id: string): TraceInput => ({
    target: { metric: id },
    label: evaluations.get(id)?.metric.label ?? id,
    result: resultOf(evaluations, { metric: id }) ?? "–",
  })
  if (value.kind === "number")
    return { ...base, result, rows: value.rows, inputs: value.inputs.map(input) }
  if (value.kind === "rows") return { ...base, result, rows: value.rows, inputs: [] }
  const part = partsOf(value).find((each) => each.key === target.part)
  if (part)
    return {
      ...base,
      label: "perWeek" in metric.formula ? `${metric.label}, week of ${part.key}` : `${metric.label}: ${part.key}`,
      result,
      rows: part.rows,
      inputs: [input(metric.id)],
    }
  return {
    ...base,
    result,
    parts: value.parts.map((each) => ({ key: each.key, result: formatValue(each.value, "number") })),
    rows: value.rows,
    inputs: [],
  }
}

