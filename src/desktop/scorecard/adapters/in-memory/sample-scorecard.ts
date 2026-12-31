import type { ScorecardSource } from "../../application/ports"
import {
  firstGroups,
  firstRuns,
  moreAtOnce,
  type Part,
  type ScorecardOverview,
  type ScorecardRule,
  type Steer,
  type SteerAsk,
  type ToolAsk,
  type ToolGroup,
  type ToolSectionId,
  type ToolShow,
} from "../../model/scorecard"
import { sampleCalls, type SampleCall } from "./sample-calls"
import { finished, sampleNow, sampleRules, sampleSteers } from "./sample-facts"

export { longCalls, sampleCalls } from "./sample-calls"
export * from "./sample-facts"

export interface SampleScorecard {
  readonly overview: ScorecardOverview
  readonly calls: readonly SampleCall[]
  readonly rules: readonly ScorecardRule[]
  readonly steers: typeof sampleSteers
}

const ok = <T>(value: T) => ({ ok: true, value }) as const

function partOf<T>(
  all: readonly T[],
  keyOf: (item: T) => string,
  size: number,
  after?: string,
): Part<T> {
  const from =
    after === undefined ? 0 : all.findIndex((item) => keyOf(item) === after) + 1
  const items = all.slice(from, from + size)
  const left = all.length - from - items.length
  const last = items.at(-1)
  return {
    items,
    more: left > 0 && last !== undefined ? { left, cursor: keyOf(last) } : null,
  }
}

const keyOf = ({ kind, target }: SampleCall) => `${kind}:${target}`

const runsOf = (calls: readonly SampleCall[], key: string) =>
  calls
    .filter((call) => keyOf(call) === key)
    .map(({ run }) => run)
    .reverse()

function groupsOf(calls: readonly SampleCall[]): readonly ToolGroup[] {
  const groups = new Map<string, ToolGroup>()
  for (const call of calls) {
    const key = keyOf(call)
    const before = groups.get(key)
    groups.set(key, {
      key,
      kind: call.kind,
      target: call.target,
      runs: (before?.runs ?? 0) + 1,
      failures: (before?.failures ?? 0) + (call.run.end.state === "failed" ? 1 : 0),
      latest: call.run,
    })
  }
  return [...groups.values()].sort((a, b) => b.runs - a.runs)
}

const isFailing = ({ kind, latest }: ToolGroup) =>
  kind === "command" && latest.end.state === "failed"

const sectionOf = ({ kind }: ToolGroup): ToolSectionId =>
  kind === "read" || kind === "search" ? "look" : kind

const sectionsShown: Readonly<Record<ToolShow, readonly ToolSectionId[]>> = {
  everything: ["failing", "command", "edit", "look", "other"],
  look: ["look"],
  edit: ["edit"],
  command: ["command"],
  failed: ["failed"],
}

function groupsIn(
  calls: readonly SampleCall[],
  { find, show }: ToolAsk,
  section: ToolSectionId,
): readonly ToolGroup[] {
  const words = find.trim().toLowerCase()
  const found = groupsOf(calls).filter(({ target }) =>
    target.toLowerCase().includes(words),
  )
  if (section === "failing") return found.filter(isFailing)
  if (section === "failed")
    return found
      .filter(({ failures }) => failures > 0)
      .sort((a, b) => Number(isFailing(b)) - Number(isFailing(a)))
  return found.filter(
    (group) =>
      sectionOf(group) === section && !(show === "everything" && isFailing(group)),
  )
}

function steersFor(all: typeof sampleSteers, ask: SteerAsk): readonly Steer[] {
  return all.filter(
    (steer) =>
      (ask.place === "everywhere" ||
        (ask.place === "chat" ? steer.isThisChat : steer.project === "here")) &&
      (ask.kind === "any" || steer.kind === ask.kind) &&
      steer.atMs >= sampleNow - ask.days * 86_400_000 &&
      !(ask.isUnsentOnly && steer.sentAtMs !== null),
  )
}

export function sampleScorecard(changed: Partial<SampleScorecard> = {}): ScorecardSource {
  const { overview, calls, rules } = {
    overview: finished,
    calls: sampleCalls,
    rules: sampleRules,
    ...changed,
  }
  let steers = changed.steers ?? sampleSteers
  const groupPart = (
    ask: ToolAsk,
    section: ToolSectionId,
    size: number,
    after?: string,
  ) => partOf(groupsIn(calls, ask, section), ({ key }) => key, size, after)
  return {
    overview: async () => ok(overview),
    tools: async (_, ask) =>
      ok(
        sectionsShown[ask.show].map((id) => {
          const groups = groupsIn(calls, ask, id)
          return {
            id,
            count:
              id === "failing" || id === "failed"
                ? groups.length
                : groups.reduce((sum, { runs }) => sum + runs, 0),
            groups: groupPart(ask, id, firstGroups(ask)),
          }
        }),
      ),
    moreTools: async (_, ask, section, cursor) =>
      ok(groupPart(ask, section, moreAtOnce, cursor)),
    runs: async (_, key, cursor) =>
      ok(
        partOf(
          runsOf(calls, key),
          ({ id }) => id,
          cursor === undefined ? firstRuns : moreAtOnce,
          cursor,
        ),
      ),
    rules: async () => ok(rules),
    steers: async (_, ask, cursor) => {
      const all = steersFor(steers, { ...ask, isUnsentOnly: false })
      return ok({
        steers: partOf(steersFor(steers, ask), ({ id }) => id, moreAtOnce, cursor),
        sentBefore: all.filter(({ sentAtMs }) => sentAtMs !== null).length,
      })
    },
    send: async (_, { steerIds }) => {
      steers = steers.map((steer) =>
        steerIds.includes(steer.id) ? { ...steer, sentAtMs: sampleNow } : steer,
      )
      return ok({ sessionId: "steers-chat" })
    },
  }
}
