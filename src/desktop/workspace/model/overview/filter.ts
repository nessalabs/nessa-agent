import type { SessionSummary } from "../workspace-index"

export type AgentsScope = "ongoing" | "all"

export type AgentsRange = "any" | "today" | "week" | "month"

export interface SessionTag {
  readonly id: string
  readonly label: string
}

export interface AgentsFilter {
  readonly scope: AgentsScope
  readonly range: AgentsRange
  readonly tags: readonly string[]
}

export const defaultFilter: AgentsFilter = { scope: "ongoing", range: "any", tags: [] }

export const scopeLabels: Readonly<Record<AgentsScope, string>> = {
  ongoing: "Ongoing",
  all: "All",
}

export const rangeLabels: Readonly<Record<AgentsRange, string>> = {
  any: "Any time",
  today: "Today",
  week: "Last 7 days",
  month: "Last 30 days",
}

export const scopes: readonly AgentsScope[] = ["ongoing", "all"]
export const ranges: readonly AgentsRange[] = ["any", "today", "week", "month"]

const keyed: readonly (AgentsScope | AgentsRange)[] = [...scopes, ...ranges]

export function choiceKey(choice: AgentsScope | AgentsRange): string {
  return String(keyed.indexOf(choice) + 1)
}

const day = 24 * 60 * 60 * 1000

function startOfDay(at: number): number {
  const date = new Date(at)
  return new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime()
}

export function rangeStart(range: AgentsRange, now: number): number {
  switch (range) {
    case "any":
      return -Infinity
    case "today":
      return startOfDay(now)
    case "week":
      return startOfDay(now) - 6 * day
    case "month":
      return startOfDay(now) - 29 * day
  }
}

export const sessionTags: readonly SessionTag[] = []
const untagged: readonly string[] = []
export const tagsOf = (_session: SessionSummary): readonly string[] => untagged

export type TagsOf = (session: SessionSummary) => readonly string[]

function tagged(session: SessionSummary, filter: AgentsFilter, tags: TagsOf): boolean {
  if (filter.tags.length === 0) return true
  const carried = tags(session)
  return filter.tags.some((tag) => carried.includes(tag))
}

export function listsWaiting(
  session: SessionSummary,
  filter: AgentsFilter,
  tags: TagsOf = tagsOf,
): boolean {
  return session.status === "needs-you" && tagged(session, filter, tags)
}

export function passes(
  session: SessionSummary,
  filter: AgentsFilter,
  now: number,
  tags: TagsOf = tagsOf,
): boolean {
  if (session.status === "needs-you") return listsWaiting(session, filter, tags)
  if (filter.scope === "ongoing" && session.status === "idle") return false
  if (session.updatedAt < rangeStart(filter.range, now)) return false
  return tagged(session, filter, tags)
}

export function filterLabel(filter: AgentsFilter): string {
  const scope = scopeLabels[filter.scope]
  return filter.range === "any" ? scope : `${scope} · ${rangeLabels[filter.range]}`
}

export function parseFilter(stored: unknown): AgentsFilter {
  if (typeof stored !== "string") return defaultFilter
  let value: unknown
  try {
    value = JSON.parse(stored)
  } catch {
    return defaultFilter
  }
  if (typeof value !== "object" || value === null) return defaultFilter
  const read = (key: string): unknown =>
    Object.hasOwn(value, key) ? (value as Record<string, unknown>)[key] : undefined
  const scope = read("scope")
  const range = read("range")
  const tags = read("tags")
  return {
    scope: scopes.find((each) => each === scope) ?? defaultFilter.scope,
    range: ranges.find((each) => each === range) ?? defaultFilter.range,
    tags: Array.isArray(tags)
      ? tags.filter(
          (tag): tag is string =>
            typeof tag === "string" && sessionTags.some((known) => known.id === tag),
        )
      : [],
  }
}

export function serializeFilter(filter: AgentsFilter): string {
  return JSON.stringify(filter)
}
