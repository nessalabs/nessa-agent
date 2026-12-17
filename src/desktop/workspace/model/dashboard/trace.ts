import { ruleOf, type DashboardSource, type Formula, type Match, type Metric, type Where } from "./dashboard"
import { formatValue, type Evaluations, type Part } from "./evaluate"

export interface TraceTarget {
  readonly metric: string
  readonly part?: string
}

export function sameTarget(a: TraceTarget, b: TraceTarget): boolean {
  return a.metric === b.metric && a.part === b.part
}

export interface Trace {
  readonly target: TraceTarget
  readonly label: string
  readonly description: string
  readonly result: string
  readonly code: string
  readonly source: DashboardSource
  readonly rows: readonly number[]
  readonly inputs: readonly { readonly target: TraceTarget; readonly label: string; readonly result: string }[]
  readonly problem?: string
}

function rowName(source: DashboardSource): string {
  const id = source.id.replace(/[^A-Za-z0-9_]/g, "_")
  return id.endsWith("s") && id.length > 1 ? id.slice(0, -1) : "row"
}

function sourceName(source: DashboardSource): string {
  return source.id.replace(/[^A-Za-z0-9_]/g, "_")
}

function literal(value: string | number | boolean | null): string {
  return JSON.stringify(value)
}

function arrayField(source: DashboardSource, field: string): boolean {
  return source.rows.some((row) => Array.isArray(row[field]))
}

function test(source: DashboardSource, item: string, field: string, match: Match): string {
  const read = `${item}.${field}`
  const many = arrayField(source, field)
  const rule = ruleOf(match)
  switch (rule.kind) {
    case "is":
      return many ? `${read}.includes(${literal(rule.value)})` : `${read} === ${literal(rule.value)}`
    case "any":
      return many
        ? `${read}.some((value) => ${JSON.stringify(rule.values)}.includes(value))`
        : `${JSON.stringify(rule.values)}.includes(${read})`
    case "not":
      return many ? `!${read}.includes(${literal(rule.value)})` : `${read} !== ${literal(rule.value)}`
    case "matches": {
      const pattern = `/${rule.pattern.replace(/\//g, "\\/")}/i`
      return many ? `${read}.some((value) => ${pattern}.test(value))` : `${pattern}.test(${read})`
    }
  }
}

function filtered(source: DashboardSource, where: Where | undefined, indent: string): string {
  const item = rowName(source)
  const tests = Object.entries(where ?? {}).map(([field, match]) =>
    test(source, item, field, match),
  )
  const list = sourceName(source)
  if (tests.length === 0) return list
  return `${list}\n${indent}  .filter((${item}) => ${tests.join(" && ")})`
}

function withPart(where: Where | undefined, field: string, key: string): Where {
  return { ...where, [field]: key }
}

export function formulaCode(metric: Metric, source: DashboardSource, part?: string): string {
  const formula: Formula = metric.formula
  const item = rowName(source)
  if ("count" in formula) return `${filtered(source, formula.count.where, "")}\n  .length`
  if ("ratio" in formula) {
    const { of, to } = formula.ratio
    return metric.format === "percent"
      ? `Math.round((${of} / ${to}) * 100)`
      : `${of} / ${to}`
  }
  if ("median" in formula) {
    const [from, until] = formula.median.daysBetween
    return [
      "median(",
      `  ${filtered(source, formula.median.where, "  ")}`,
      `    .map((${item}) => daysBetween(${item}.${from}, ${item}.${until})),`,
      ")",
    ].join("\n")
  }
  if ("countBy" in formula) {
    const { field, where, top } = formula.countBy
    if (part !== undefined) return `${filtered(source, withPart(where, field, part), "")}\n  .length`
    const values = arrayField(source, field)
      ? `${filtered(source, where, "  ")}\n    .flatMap((${item}) => ${item}.${field})`
      : `${filtered(source, where, "  ")}\n    .map((${item}) => ${item}.${field})`
    return `countBy(\n  ${values},\n)${top === undefined ? "" : `\n  .slice(0, ${top})`}`
  }
  if ("perWeek" in formula) {
    const { field, where } = formula.perWeek
    const tests = Object.entries(where ?? {}).map(([name, match]) =>
      test(source, item, name, match),
    )
    if (part !== undefined)
      return `${sourceName(source)}\n  .filter((${item}) => ${[
        ...tests,
        `weekOf(${item}.${field}) === ${literal(part)}`,
      ].join(" && ")})\n  .length`
    return `countBy(\n  ${filtered(source, where, "  ")}\n    .map((${item}) => weekOf(${item}.${field})),\n)`
  }
  return filtered(source, formula.rows.where, "")
}

function partOf(parts: readonly Part[], key: string | undefined): Part | undefined {
  return key === undefined ? undefined : parts.find((part) => part.key === key)
}

function partLabel(metric: Metric, key: string): string {
  return "perWeek" in metric.formula ? `${metric.label}, week of ${key}` : `${metric.label}: ${key}`
}

export function resultOf(evaluations: Evaluations, target: TraceTarget): string | undefined {
  const evaluation = evaluations.get(target.metric)
  if (!evaluation) return undefined
  const { value, metric } = evaluation
  switch (value.kind) {
    case "number":
      return target.part === undefined ? formatValue(value.value, metric.format) : undefined
    case "groups":
    case "series": {
      if (target.part === undefined) return formatValue(value.rows.length, "number")
      const part = partOf(value.parts, target.part)
      return part ? formatValue(part.value, "number") : undefined
    }
    case "rows":
      return target.part === undefined ? formatValue(value.rows.length, "number") : undefined
    case "problem":
      return undefined
  }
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
    return { ...base, result: "–", rows: [], inputs: [], problem: value.problem }
  const result = resultOf(evaluations, target)
  if (result === undefined) return undefined
  if (value.kind === "number")
    return {
      ...base,
      result,
      rows: value.rows,
      inputs: value.inputs.map((input) => ({
        target: { metric: input },
        label: evaluations.get(input)?.metric.label ?? input,
        result: resultOf(evaluations, { metric: input }) ?? "–",
      })),
    }
  if (value.kind === "rows") return { ...base, result, rows: value.rows, inputs: [] }
  const part = partOf(value.parts, target.part)
  return part
    ? {
        ...base,
        label: partLabel(metric, part.key),
        result,
        rows: part.rows,
        inputs: [{ target: { metric: metric.id }, label: metric.label, result: formatValue(value.rows.length, "number") }],
      }
    : { ...base, result, rows: value.rows, inputs: [] }
}

export function traceable(evaluations: Evaluations, target: TraceTarget): boolean {
  return traceOf(evaluations, target) !== undefined
}
