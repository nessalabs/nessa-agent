import type { SessionSummary } from "../workspace-index"
import {
  isOverviewTerminalAgent,
  terminalOverviewGroup,
  type TerminalEntry,
} from "../terminal"
import {
  passes,
  rangeStart,
  tagsOf as sessionTagsOf,
  type AgentsFilter,
  type TagsOf,
} from "./filter"

export type AgentsGroup = "needsYou" | "working" | "finished" | "earlier"

export const agentsGroups: readonly AgentsGroup[] = [
  "needsYou",
  "working",
  "finished",
  "earlier",
]

export function groupOf(session: SessionSummary): AgentsGroup {
  switch (session.status) {
    case "needs-you":
      return "needsYou"
    case "running":
      return "working"
    case "idle":
      return session.unread ? "finished" : "earlier"
  }
}

export function inGroup(session: SessionSummary, group: AgentsGroup | null): boolean {
  return group === null || groupOf(session) === group
}

export interface Held {
  readonly sessionId: string
  readonly updatedAt: number
}

export interface AgentsGlance {
  readonly needsYou: readonly string[]
  readonly working: readonly string[]
  readonly finished: readonly string[]
  readonly earlier: readonly string[]
  readonly hidden: number
  readonly counts: Readonly<Record<AgentsGroup, number>>
  readonly group: AgentsGroup | null
}

export interface GlanceContext {
  readonly filter: AgentsFilter
  readonly group?: AgentsGroup | null
  readonly now: number
  readonly tagsOf?: TagsOf
  readonly looking?: string | null
  readonly terminals?: readonly TerminalEntry[]
}

function terminalPasses(
  terminal: TerminalEntry,
  of: AgentsGroup,
  filter: AgentsFilter,
  now: number,
): boolean {
  if (filter.tags.length > 0) return false
  if (of === "needsYou") return true
  if (filter.scope === "ongoing" && of !== "working") return false
  const updatedAt = terminal.programStatus?.updatedAtMs ?? terminal.startedAtMs
  return updatedAt >= rangeStart(filter.range, now)
}

export function agentsGlance(
  sessions: readonly SessionSummary[],
  held: readonly Held[],
  {
    filter,
    group = null,
    now,
    tagsOf = sessionTagsOf,
    looking = null,
    terminals = [],
  }: GlanceContext,
): AgentsGlance {
  const listed = new Map(sessions.map((session) => [session.id, session]))
  const holding = new Map(
    held
      .filter((hold) => listed.has(hold.sessionId))
      .map((hold) => [hold.sessionId, hold]),
  )
  const lists: Record<AgentsGroup, Array<{ id: string; updatedAt: number }>> = {
    needsYou: [],
    working: [],
    finished: [],
    earlier: [],
  }
  const counts: Record<AgentsGroup, number> = {
    needsYou: 0,
    working: 0,
    finished: 0,
    earlier: 0,
  }
  let hidden = 0
  for (const session of sessions) {
    if (holding.has(session.id)) continue
    const of = groupOf(session)
    const through = passes(session, filter, now, tagsOf)
    if (through) counts[of] += 1
    if (session.id === looking || (through && inGroup(session, group)))
      lists[of].push({ id: session.id, updatedAt: session.updatedAt })
    else if (!through && inGroup(session, group)) hidden += 1
  }
  for (const terminal of terminals) {
    if (!isOverviewTerminalAgent(terminal)) continue
    const of = terminalOverviewGroup(terminal)
    const through = terminalPasses(terminal, of, filter, now)
    if (through) counts[of] += 1
    const inChosen = group === null || of === group
    if (terminal.id === looking || (through && inChosen)) {
      lists[of].push({
        id: terminal.id,
        updatedAt: terminal.programStatus?.updatedAtMs ?? terminal.startedAtMs,
      })
    } else if (!through && inChosen) {
      hidden += 1
    }
  }
  const byNewest = (
    a: { id: string; updatedAt: number },
    b: { id: string; updatedAt: number },
  ) => b.updatedAt - a.updatedAt || (a.id < b.id ? -1 : 1)
  const ids = (of: AgentsGroup) => lists[of].sort(byNewest).map((entry) => entry.id)
  const needsYou = [
    ...lists.needsYou,
    ...[...holding.values()]
      .filter(
        (hold) => hold.sessionId === looking || group === null || group === "needsYou",
      )
      .map((hold) => ({ id: hold.sessionId, updatedAt: hold.updatedAt })),
  ]
    .sort((a, b) => b.updatedAt - a.updatedAt || (a.id < b.id ? -1 : 1))
    .map((entry) => entry.id)
  return {
    needsYou,
    working: ids("working"),
    finished: ids("finished"),
    earlier: ids("earlier"),
    hidden,
    counts,
    group,
  }
}

export function quietOf(glance: AgentsGlance): AgentsGroup | "all" | null {
  if (glance.group !== null)
    return glance[glance.group].length === 0 ? glance.group : null
  return readingOrder(glance).length === 0 ? "all" : null
}

export function sameGlance(a: AgentsGlance, b: AgentsGlance): boolean {
  const same = (x: readonly string[], y: readonly string[]) =>
    x.length === y.length && x.every((id, index) => id === y[index])
  return (
    same(a.needsYou, b.needsYou) &&
    same(a.working, b.working) &&
    same(a.finished, b.finished) &&
    same(a.earlier, b.earlier) &&
    a.hidden === b.hidden &&
    a.group === b.group &&
    agentsGroups.every((group) => a.counts[group] === b.counts[group])
  )
}

export function readingOrder(glance: AgentsGlance): readonly string[] {
  return [...glance.needsYou, ...glance.working, ...glance.finished, ...glance.earlier]
}
