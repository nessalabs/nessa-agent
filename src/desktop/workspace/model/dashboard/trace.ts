import {
  inputsOf,
  ruleOf,
  type DashboardSource,
  type Formula,
  type Match,
  type Metric,
  type Scalar,
  type Where,
} from "./dashboard"
import {
  formatValue,
  formulaHelpers,
  headlineOf,
  noValue,
  type Evaluations,
  type Part,
  type Value,
} from "./evaluate"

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
  readonly code?: string
  readonly source: DashboardSource
  readonly rows: readonly number[]
  readonly inputs: readonly TraceInput[]
  readonly problem?: string
}

const reserved: ReadonlySet<string> = new Set([
  ...Object.keys(formulaHelpers),
  "metric",
  "Math",
  "break",
  "case",
  "catch",
  "class",
  "const",
  "continue",
  "debugger",
  "default",
  "delete",
  "do",
  "else",
  "enum",
  "export",
  "extends",
  "false",
  "finally",
  "for",
  "function",
  "if",
  "import",
  "in",
  "instanceof",
  "new",
  "null",
  "return",
  "super",
  "switch",
  "this",
  "throw",
  "true",
  "try",
  "typeof",
  "var",
  "void",
  "while",
  "with",
  "yield",
  "let",
  "static",
  "implements",
  "interface",
  "package",
  "private",
  "protected",
  "public",
  "await",
  "async",
  "of",
  "undefined",
  "NaN",
  "Infinity",
  "arguments",
  "eval",
])

const identifier = /^[A-Za-z_$][A-Za-z0-9_$]*$/

function nameable(text: string): boolean {
  return identifier.test(text) && !reserved.has(text)
}

export function listName(source: DashboardSource): string {
  return nameable(source.id) ? source.id : "rows"
}

function rowName(source: DashboardSource): string {
  const id = listName(source)
  const single = id.endsWith("s") && id.length > 1 ? id.slice(0, -1) : "row"
  return [single, "row", "item"].find((name) => nameable(name) && name !== id) ?? "each"
}

export function inputName(id: string): string {
  return nameable(id) ? id : `metric(${JSON.stringify(id)})`
}

function read(item: string, name: string): string {
  return identifier.test(name) ? `${item}.${name}` : `${item}[${JSON.stringify(name)}]`
}

function literal(value: Scalar): string {
  return JSON.stringify(value)
}

function isTest(cell: string, value: Scalar): string {
  return `is(${cell}, ${literal(value)})`
}

function test(item: string, name: string, match: Match): string {
  const cell = read(item, name)
  const rule = ruleOf(match)
  switch (rule.kind) {
    case "is":
      return isTest(cell, rule.value)
    case "any":
      return `(${rule.values.map((value) => isTest(cell, value)).join(" || ")})`
    case "not":
      return `!${isTest(cell, rule.value)}`
    case "contains":
      return `contains(${cell}, ${JSON.stringify(rule.text)})`
  }
}

function filtered(source: DashboardSource, tests: readonly string[]): string {
  const item = rowName(source)
  const list = listName(source)
  if (tests.length === 0) return list
  return [`${list}`, `  .filter((${item}) =>`, `    ${tests.join(" &&\n    ")})`].join(
    "\n",
  )
}

function testsOf(source: DashboardSource, where: Where | undefined): string[] {
  const item = rowName(source)
  return Object.entries(where ?? {}).map(([name, match]) => test(item, name, match))
}

function indented(code: string, by: string): string {
  return code.split("\n").join(`\n${by}`)
}

export function formulaCode(
  metric: Metric,
  source: DashboardSource,
  part?: string,
): string {
  const formula: Formula = metric.formula
  const item = rowName(source)
  if ("count" in formula)
    return `${filtered(source, testsOf(source, formula.count.where))}\n  .length`
  if ("ratio" in formula)
    return `divide(${inputName(formula.ratio.of)}, ${inputName(formula.ratio.to)})`
  if ("median" in formula) {
    const [from, until] = formula.median.daysBetween
    return [
      "median(",
      `  ${indented(filtered(source, testsOf(source, formula.median.where)), "  ")}`,
      `    .map((${item}) =>`,
      `      daysBetween(${read(item, from)}, ${read(item, until)}))`,
      `    .filter((days) => days !== undefined),`,
      ")",
    ].join("\n")
  }
  if ("countBy" in formula) {
    const { field, where, top } = formula.countBy
    const tests = testsOf(source, where)
    if (part !== undefined)
      return `${filtered(source, [...tests, `keysOf(${read(item, field)}).includes(${literal(part)})`])}\n  .length`
    return [
      "countBy(",
      `  ${indented(filtered(source, tests), "  ")}`,
      `    .flatMap((${item}) => keysOf(${read(item, field)})),`,
      ...(top === undefined ? [] : [`  ${top},`]),
      ")",
    ].join("\n")
  }
  if ("perWeek" in formula) {
    const { field, where } = formula.perWeek
    const tests = testsOf(source, where)
    if (part !== undefined)
      return `${filtered(source, [...tests, `weekOf(${read(item, field)}) === ${literal(part)}`])}\n  .length`
    return [
      "countByWeek(",
      `  ${indented(filtered(source, tests), "  ")}`,
      `    .map((${item}) => weekOf(${read(item, field)})),`,
      ")",
    ].join("\n")
  }
  return `${filtered(source, testsOf(source, formula.rows.where))}\n  .length`
}

function partsOf(value: Value): readonly Part[] {
  return value.kind === "groups" || value.kind === "series" ? value.parts : []
}

function wholeResult(value: Value, metric: Metric): string | undefined {
  if (value.kind === "groups")
    return `${value.parts.length} ${value.parts.length === 1 ? "group" : "groups"}`
  if (value.kind === "series")
    return `${value.parts.length} ${value.parts.length === 1 ? "week" : "weeks"}`
  if (value.kind === "problem") return formatValue(undefined, metric.format)
  return formatValue(headlineOf(value), metric.format)
}

export function resultOf(
  evaluations: Evaluations,
  target: TraceTarget,
): string | undefined {
  const evaluation = evaluations.get(target.metric)
  if (!evaluation) return undefined
  const { value, metric } = evaluation
  if (target.part === undefined) return wholeResult(value, metric)
  const part = partsOf(value).find((each) => each.key === target.part)
  return part ? formatValue(part.value, "number") : undefined
}

export function traceOf(
  evaluations: Evaluations,
  target: TraceTarget,
): Trace | undefined {
  const evaluation = evaluations.get(target.metric)
  if (!evaluation) return undefined
  const { metric, source, value } = evaluation
  const base = {
    target,
    source,
    label: metric.label,
    description: metric.description,
    ...(value.kind === "problem" && value.stage === "graph"
      ? {}
      : { code: formulaCode(metric, source, target.part) }),
  }
  const input = (id: string): TraceInput => ({
    target: { metric: id },
    label: evaluations.get(id)?.metric.label ?? id,
    result: resultOf(evaluations, { metric: id }) ?? noValue,
  })
  if (value.kind === "problem")
    return target.part === undefined
      ? {
          ...base,
          result: noValue,
          rows: [],
          inputs: inputsOf(metric)
            .filter((id) => evaluations.has(id))
            .map(input),
          problem: value.problem,
        }
      : undefined
  const result = resultOf(evaluations, target)
  if (result === undefined) return undefined
  if (value.kind === "number")
    return {
      ...base,
      result,
      rows: value.rows,
      inputs: value.inputs.map(input),
      ...(value.why === undefined ? {} : { problem: value.why }),
    }
  if (value.kind === "rows") return { ...base, result, rows: value.rows, inputs: [] }
  const part = partsOf(value).find((each) => each.key === target.part)
  if (part)
    return {
      ...base,
      label:
        "perWeek" in metric.formula
          ? `${metric.label}, week of ${part.key}`
          : `${metric.label}: ${part.key}`,
      result,
      rows: part.rows,
      inputs: [input(metric.id)],
    }
  return {
    ...base,
    result,
    parts: value.parts.map((each) => ({
      key: each.key,
      result: formatValue(each.value, "number"),
    })),
    rows: value.rows,
    inputs: [],
  }
}
