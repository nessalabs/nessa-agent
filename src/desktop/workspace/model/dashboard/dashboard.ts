import { evaluationBudget } from "./budget"

export const dashboardFormat = "nessa.dashboard/1"

export type Cell = string | number | boolean | null | readonly string[]

export type Row = Readonly<Record<string, Cell>>

export const refreshPeriods = ["hour", "day", "week"] as const

export type RefreshPeriod = (typeof refreshPeriods)[number]

export interface SourceScript {
  readonly command: string
  readonly every?: RefreshPeriod
}

export interface DashboardSource {
  readonly id: string
  readonly name: string
  readonly file: string
  readonly script?: SourceScript
  readonly pulledAt?: string
  readonly note?: string
  readonly rows: readonly Row[]
}

export type Match =
  | string
  | number
  | boolean
  | null
  | readonly (string | number | boolean | null)[]
  | { readonly not: string | number | boolean | null }
  | { readonly contains: string }

export type Where = Readonly<Record<string, Match>>

export type Formula =
  | { readonly count: { readonly where?: Where } }
  | { readonly ratio: { readonly of: string; readonly to: string } }
  | {
      readonly median: {
        readonly daysBetween: readonly [string, string]
        readonly where?: Where
      }
    }
  | {
      readonly countBy: {
        readonly field: string
        readonly where?: Where
        readonly top?: number
      }
    }
  | { readonly perWeek: { readonly field: string; readonly where?: Where } }
  | { readonly rows: { readonly where?: Where } }

export type MetricFormat = "number" | "percent" | "days"

export interface Metric {
  readonly id: string
  readonly label: string
  readonly description: string
  readonly source: string
  readonly formula: Formula
  readonly format: MetricFormat
}

export interface StatItem {
  readonly metric: string
  readonly of?: string
  readonly meter?: boolean
  readonly trend?: string
}

export type Block =
  | { readonly kind: "stats"; readonly items: readonly StatItem[] }
  | { readonly kind: "split"; readonly items: readonly Block[] }
  | {
      readonly kind: "donut"
      readonly title: string
      readonly metrics: readonly string[]
      readonly center?: string
    }
  | { readonly kind: "trend"; readonly metric: string }
  | { readonly kind: "bars"; readonly metric: string }
  | { readonly kind: "table"; readonly metric: string }

export const dashboardThemes = ["ink", "blue", "color"] as const

export type DashboardTheme = (typeof dashboardThemes)[number]

export interface Dashboard {
  readonly title: string
  readonly summary?: string
  readonly theme?: DashboardTheme
  readonly sources: readonly DashboardSource[]
  readonly metrics: readonly Metric[]
  readonly blocks: readonly Block[]
}

export type DashboardRead =
  | { readonly kind: "read"; readonly dashboard: Dashboard }
  | { readonly kind: "unreadable"; readonly problem: string }

class Unreadable extends Error {}

type Json = unknown

function record(value: Json, where: string): Readonly<Record<string, Json>> {
  if (typeof value !== "object" || value === null || Array.isArray(value))
    throw new Unreadable(`${where} is not an object`)
  return value as Readonly<Record<string, Json>>
}

function list(value: Json, where: string): readonly Json[] {
  if (!Array.isArray(value)) throw new Unreadable(`${where} is not a list`)
  return value
}

function text(value: Json, where: string): string {
  if (typeof value !== "string" || value.trim() === "")
    throw new Unreadable(`${where} is missing`)
  return value
}

function optionalText(value: Json, where: string): string | undefined {
  return value === undefined ? undefined : text(value, where)
}

function isScalar(value: Json): value is string | number | boolean | null {
  return (
    value === null ||
    typeof value === "string" ||
    typeof value === "number" ||
    typeof value === "boolean"
  )
}

function finite(value: Json): boolean {
  return typeof value !== "number" || Number.isFinite(value)
}

function cell(value: Json, where: string): Cell {
  if (isScalar(value) && finite(value)) return value
  if (Array.isArray(value) && value.every((item) => typeof item === "string"))
    return value as readonly string[]
  throw new Unreadable(`${where} is not a text, finite number, flag or list of text`)
}

function rowOf(value: Json, where: string): Row {
  const fields = record(value, where)
  const row: Record<string, Cell> = Object.create(null)
  for (const [name, field] of Object.entries(fields))
    row[name] = cell(field, `${where}.${name}`)
  return row
}

function sourceOf(value: Json, where: string): DashboardSource {
  const fields = record(value, where)
  const script =
    fields.script === undefined ? undefined : scriptOf(fields.script, `${where}.script`)
  const pulledAt = optionalText(fields.pulledAt, `${where}.pulledAt`)
  const note = optionalText(fields.note, `${where}.note`)
  return {
    id: text(fields.id, `${where}.id`),
    name: text(fields.name, `${where}.name`),
    file: text(fields.file, `${where}.file`),
    ...(script === undefined ? {} : { script }),
    ...(pulledAt === undefined ? {} : { pulledAt }),
    ...(note === undefined ? {} : { note }),
    rows: list(fields.rows, `${where}.rows`).map((row, index) =>
      rowOf(row, `${where}.rows[${index}]`),
    ),
  }
}

function matchOf(value: Json, where: string): Match {
  if (isScalar(value) && finite(value)) return value
  if (
    Array.isArray(value) &&
    value.length > 0 &&
    value.every((item) => isScalar(item) && finite(item))
  )
    return value
  const fields = record(value, where)
  if (Object.hasOwn(fields, "not") && isScalar(fields.not) && finite(fields.not))
    return { not: fields.not }
  if (Object.hasOwn(fields, "contains")) {
    const wanted = text(fields.contains, `${where}.contains`)
    if (wanted === "") throw new Unreadable(`${where}.contains is empty`)
    return { contains: wanted }
  }
  throw new Unreadable(
    `${where} is not a value (numbers finite), a list, not or contains`,
  )
}

function whereOf(value: Json, where: string): Where | undefined {
  if (value === undefined) return undefined
  const fields = record(value, where)
  return Object.fromEntries(
    Object.entries(fields).map(([field, match]) => [
      field,
      matchOf(match, `${where}.${field}`),
    ]),
  )
}

function withWhere<T extends object>(
  body: T,
  where: Where | undefined,
): T & { where?: Where } {
  return where === undefined ? body : { ...body, where }
}

function formulaOf(value: Json, where: string): Formula {
  const fields = record(value, where)
  const names = Object.keys(fields)
  if (names.length !== 1) throw new Unreadable(`${where} must name one operation`)
  const name = names[0] ?? ""
  const body = record(fields[name], `${where}.${name}`)
  const at = `${where}.${name}`
  const filter = whereOf(body.where, `${at}.where`)
  switch (name) {
    case "count":
      return { count: withWhere({}, filter) }
    case "ratio":
      return { ratio: { of: text(body.of, `${at}.of`), to: text(body.to, `${at}.to`) } }
    case "median": {
      const pair = list(body.daysBetween, `${at}.daysBetween`)
      if (pair.length !== 2)
        throw new Unreadable(`${at}.daysBetween must name two fields`)
      return {
        median: withWhere(
          {
            daysBetween: [
              text(pair[0], `${at}.daysBetween[0]`),
              text(pair[1], `${at}.daysBetween[1]`),
            ] as const,
          },
          filter,
        ),
      }
    }
    case "countBy": {
      const top = body.top
      if (
        top !== undefined &&
        (typeof top !== "number" ||
          !Number.isInteger(top) ||
          top < 1 ||
          top > evaluationBudget.parts)
      )
        throw new Unreadable(
          `${at}.top is not a whole number from 1 to ${evaluationBudget.parts}`,
        )
      return {
        countBy: withWhere(
          {
            field: text(body.field, `${at}.field`),
            ...(top === undefined ? {} : { top }),
          },
          filter,
        ),
      }
    }
    case "perWeek":
      return { perWeek: withWhere({ field: text(body.field, `${at}.field`) }, filter) }
    case "rows":
      return { rows: withWhere({}, filter) }
    default:
      throw new Unreadable(`${where} names an unknown operation, ${name}`)
  }
}

const formats: readonly MetricFormat[] = ["number", "percent", "days"]

function metricOf(value: Json, where: string): Metric {
  const fields = record(value, where)
  const format = fields.format ?? "number"
  if (!formats.some((known) => known === format))
    throw new Unreadable(`${where}.format is not number, percent or days`)
  return {
    id: text(fields.id, `${where}.id`),
    label: text(fields.label, `${where}.label`),
    description: text(fields.description, `${where}.description`),
    source: text(fields.source, `${where}.source`),
    formula: formulaOf(fields.formula, `${where}.formula`),
    format: format as MetricFormat,
  }
}

function statOf(value: Json, where: string): StatItem {
  const fields = record(value, where)
  const of = optionalText(fields.of, `${where}.of`)
  const trend = optionalText(fields.trend, `${where}.trend`)
  return {
    metric: text(fields.metric, `${where}.metric`),
    ...(of === undefined ? {} : { of }),
    ...(fields.meter === true ? { meter: true } : {}),
    ...(trend === undefined ? {} : { trend }),
  }
}

function parts(items: readonly Json[], where: string): readonly Json[] {
  if (items.length > evaluationBudget.parts)
    throw new Unreadable(`${where} holds more than ${evaluationBudget.parts} items`)
  return items
}

function blockOf(value: Json, where: string, depth = 0): Block {
  if (depth > evaluationBudget.nesting)
    throw new Unreadable(
      `${where} nests more than ${evaluationBudget.nesting} splits deep`,
    )
  const fields = record(value, where)
  if (fields.kind === "donut") {
    const named = list(fields.metrics, `${where}.metrics`)
    if (new Set(named).size !== named.length)
      throw new Unreadable(`${where}.metrics names a metric twice`)
  }
  switch (fields.kind) {
    case "stats":
      return {
        kind: "stats",
        items: parts(list(fields.items, `${where}.items`), `${where}.items`).map(
          (item, index) => statOf(item, `${where}.items[${index}]`),
        ),
      }
    case "split":
      return {
        kind: "split",
        items: list(fields.items, `${where}.items`).map((item, index) =>
          blockOf(item, `${where}.items[${index}]`, depth + 1),
        ),
      }
    case "donut": {
      const center = optionalText(fields.center, `${where}.center`)
      return {
        kind: "donut",
        title: text(fields.title, `${where}.title`),
        ...(center === undefined ? {} : { center }),
        metrics: parts(list(fields.metrics, `${where}.metrics`), `${where}.metrics`).map(
          (metric, index) => text(metric, `${where}.metrics[${index}]`),
        ),
      }
    }
    case "trend":
    case "bars":
    case "table":
      return { kind: fields.kind, metric: text(fields.metric, `${where}.metric`) }
    default:
      throw new Unreadable(
        `${where}.kind is not stats, split, donut, trend, bars or table`,
      )
  }
}

export function inputsOf(metric: Metric | undefined): readonly string[] {
  return metric && "ratio" in metric.formula
    ? [metric.formula.ratio.of, metric.formula.ratio.to]
    : []
}

export type Gives = "number" | "groups" | "series" | "rows"

export function givesOf(formula: Formula): Gives {
  if ("countBy" in formula) return "groups"
  if ("perWeek" in formula) return "series"
  if ("rows" in formula) return "rows"
  return "number"
}

const givesSaid: Readonly<Record<Gives, string>> = {
  number: "a number",
  groups: "groups",
  series: "weeks",
  rows: "rows",
}

const anything: readonly Gives[] = ["number", "groups", "series", "rows"]
const countable: readonly Gives[] = ["number", "rows"]

interface Use {
  readonly by: string
  readonly metric: string
  readonly takes: readonly Gives[]
}

function blockUses(blocks: readonly Block[]): readonly Use[] {
  return blocks.flatMap((block): readonly Use[] => {
    switch (block.kind) {
      case "stats":
        return block.items.flatMap((item) => [
          { by: "A stat", metric: item.metric, takes: anything },
          ...(item.meter
            ? [{ by: "A meter", metric: item.metric, takes: ["number"] as const }]
            : []),
          ...(item.of === undefined
            ? []
            : [{ by: "A stat's whole", metric: item.of, takes: countable }]),
          ...(item.trend === undefined
            ? []
            : [{ by: "A stat's trend", metric: item.trend, takes: ["series"] as const }]),
        ])
      case "split":
        return blockUses(block.items)
      case "donut":
        return [
          ...block.metrics,
          ...(block.center === undefined ? [] : [block.center]),
        ].map((metric) => ({ by: "A donut", metric, takes: countable }))
      case "trend":
        return [{ by: "A trend block", metric: block.metric, takes: ["series"] }]
      case "bars":
        return [{ by: "A bars block", metric: block.metric, takes: ["groups", "series"] }]
      case "table":
        return [{ by: "A table block", metric: block.metric, takes: ["rows"] }]
    }
  })
}

function refuseUse(use: Use, gives: Gives, verb: string): never {
  throw new Unreadable(
    `${use.by} ${verb} ${use.metric}, which gives ${givesSaid[gives]}, not ${use.takes.map((each) => givesSaid[each]).join(" or ")}`,
  )
}

function meters(blocks: readonly Block[]): readonly string[] {
  return blocks.flatMap((block): readonly string[] =>
    block.kind === "stats"
      ? block.items.filter((item) => item.meter).map((item) => item.metric)
      : block.kind === "split"
        ? meters(block.items)
        : [],
  )
}

export const summaryPlaceholder = /\{([A-Za-z0-9_-]+)\}/g

function checkReferences(dashboard: Dashboard): void {
  const sources = new Set<string>()
  for (const source of dashboard.sources) {
    if (sources.has(source.id))
      throw new Unreadable(`Two sources are called ${source.id}`)
    sources.add(source.id)
  }
  const metrics = new Map<string, Metric>()
  for (const metric of dashboard.metrics) {
    if (metrics.has(metric.id))
      throw new Unreadable(`Two metrics are called ${metric.id}`)
    metrics.set(metric.id, metric)
    if (!sources.has(metric.source))
      throw new Unreadable(
        `${metric.id} reads a source that is not here, ${metric.source}`,
      )
  }
  for (const metric of dashboard.metrics)
    if (metric.format !== "number" && givesOf(metric.formula) !== "number")
      throw new Unreadable(
        `${metric.id} is shown as ${metric.format}, but it gives ${givesSaid[givesOf(metric.formula)]}, not a number`,
      )
  for (const metric of dashboard.metrics)
    for (const input of inputsOf(metric)) {
      const read = metrics.get(input)
      if (!read)
        throw new Unreadable(`${metric.id} divides a metric that is not here, ${input}`)
      if (read.source !== metric.source)
        throw new Unreadable(`${metric.id} divides ${input}, which reads another source`)
      const gives = givesOf(read.formula)
      if (!countable.includes(gives))
        refuseUse({ by: metric.id, metric: input, takes: countable }, gives, "divides")
    }
  for (const use of blockUses(dashboard.blocks)) {
    const read = metrics.get(use.metric)
    if (!read)
      throw new Unreadable(`A block shows a metric that is not here, ${use.metric}`)
    const gives = givesOf(read.formula)
    if (!use.takes.includes(gives)) refuseUse(use, gives, "shows")
  }
  for (const id of meters(dashboard.blocks))
    if (metrics.get(id)?.format !== "percent")
      throw new Unreadable(`A meter shows ${id}, which is not a percent`)
  for (const [, id] of (dashboard.summary ?? "").matchAll(summaryPlaceholder))
    if (id !== undefined && !metrics.has(id))
      throw new Unreadable(`The summary names a metric that is not here, ${id}`)
}

function scriptOf(value: Json, where: string): SourceScript {
  const fields = record(value, where)
  const command = text(fields.command, `${where}.command`)
  if (fields.every === undefined) return { command }
  const every = refreshPeriods.find((each) => each === fields.every)
  if (every === undefined)
    throw new Unreadable(`${where}.every is not one of ${refreshPeriods.join(", ")}`)
  return { command, every }
}

function themeOf(value: Json | undefined): DashboardTheme | undefined {
  if (value === undefined) return undefined
  const theme = dashboardThemes.find((each) => each === value)
  if (theme === undefined)
    throw new Unreadable(`theme is not one of ${dashboardThemes.join(", ")}`)
  return theme
}

export function readDashboard(textOfFile: string): DashboardRead {
  try {
    let json: Json
    try {
      json = JSON.parse(textOfFile)
    } catch {
      throw new Unreadable("The file is not JSON")
    }
    const fields = record(json, "The file")
    if (fields.format !== dashboardFormat)
      throw new Unreadable(`The file is not a ${dashboardFormat} dashboard`)
    const summary = optionalText(fields.summary, "summary")
    const theme = themeOf(fields.theme)
    const dashboard: Dashboard = {
      title: text(fields.title, "title"),
      ...(summary === undefined ? {} : { summary }),
      ...(theme === undefined ? {} : { theme }),
      sources: list(fields.sources, "sources").map((source, index) =>
        sourceOf(source, `sources[${index}]`),
      ),
      metrics: list(fields.metrics, "metrics").map((metric, index) =>
        metricOf(metric, `metrics[${index}]`),
      ),
      blocks: list(fields.blocks, "blocks").map((block, index) =>
        blockOf(block, `blocks[${index}]`),
      ),
    }
    checkReferences(dashboard)
    return { kind: "read", dashboard }
  } catch (error) {
    if (error instanceof Unreadable) return { kind: "unreadable", problem: error.message }
    throw error
  }
}

export type Scalar = string | number | boolean | null

export type MatchRule =
  | { readonly kind: "is"; readonly value: Scalar }
  | { readonly kind: "any"; readonly values: readonly Scalar[] }
  | { readonly kind: "not"; readonly value: Scalar }
  | { readonly kind: "contains"; readonly text: string }

export function ruleOf(match: Match): MatchRule {
  if (isScalar(match)) return { kind: "is", value: match }
  if (Array.isArray(match)) return { kind: "any", values: match as readonly Scalar[] }
  const rule = match as { readonly not: Scalar } | { readonly contains: string }
  return "not" in rule
    ? { kind: "not", value: rule.not }
    : { kind: "contains", text: rule.contains }
}
