import type { NextPart, ScorecardSource } from "../../application/ports"
import {
  type After,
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

function partFrom<T>(
  all: readonly T[],
  keyOf: (item: T) => string,
  from: number,
  limit: number,
): Part<T> {
  const items = all.slice(from, from + limit)
  const left = all.length - from - items.length
  const last = items.at(-1)
  return {
    items,
    more: left > 0 && last !== undefined ? { left, cursor: keyOf(last) } : null,
  }
}

function partAfter<T>(
  all: readonly T[],
  keyOf: (item: T) => string,
  { cursor, limit }: After,
): NextPart<T> {
  const at = all.findIndex((item) => keyOf(item) === cursor)
  return at < 0 ? { ok: false, why: "moved" } : ok(partFrom(all, keyOf, at + 1, limit))
}

const keyOf = ({ kind, target }: SampleCall) => `${kind}:${target}`

const idOf = ({ id }: { readonly id: string }) => id
const groupKey = ({ key }: ToolGroup) => key

const runsOf = (calls: readonly SampleCall[], key: string) =>
  calls
    .filter((call) => keyOf(call) === key)
    .map(({ run }) => run)
    .reverse()

const isFinished = ({ end }: SampleCall["run"]) =>
  end.state === "completed" || end.state === "failed"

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
      isFailing:
        call.kind === "command" &&
        (isFinished(call.run)
          ? call.run.end.state === "failed"
          : (before?.isFailing ?? false)),
      latest: call.run,
    })
  }
  return [...groups.values()].sort((a, b) => b.runs - a.runs)
}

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
  if (section === "failing") return found.filter(({ isFailing }) => isFailing)
  if (section === "failed")
    return found
      .filter(({ failures }) => failures > 0)
      .sort((a, b) => Number(b.isFailing) - Number(a.isFailing))
  return found.filter(
    (group) =>
      sectionOf(group) === section && !(show === "everything" && group.isFailing),
  )
}

function steersFor(all: typeof sampleSteers, ask: SteerAsk): readonly Steer[] {
  return all.filter(
    (steer) =>
      (ask.place === "everywhere" ||
        (ask.place === "chat" ? steer.isThisChat : steer.project === "here")) &&
      (ask.kind === "any" || steer.kind === ask.kind) &&
      (ask.days === null || steer.atMs >= sampleNow - ask.days * 86_400_000) &&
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
  const started = new Set<string>()
  return {
    overview: async () => ok(overview),
    tools: async (_, ask, limit) =>
      ok(
        sectionsShown[ask.show].map((id) => {
          const groups = groupsIn(calls, ask, id)
          return {
            id,
            count:
              id === "failing" || id === "failed"
                ? groups.length
                : groups.reduce((sum, { runs }) => sum + runs, 0),
            groups: partFrom(groups, groupKey, 0, limit),
          }
        }),
      ),
    moreTools: async (_, ask, section, after) =>
      partAfter(groupsIn(calls, ask, section), groupKey, after),
    runs: async (_, key, limit) => ok(partFrom(runsOf(calls, key), idOf, 0, limit)),
    moreRuns: async (_, key, after) => partAfter(runsOf(calls, key), idOf, after),
    rules: async () => ok(rules),
    steers: async (_, ask, limit) => ok(partFrom(steersFor(steers, ask), idOf, 0, limit)),
    moreSteers: async (_, ask, after) => partAfter(steersFor(steers, ask), idOf, after),
    send: async (_, { requestId, steerIds }) => {
      if (!started.has(requestId))
        steers = steers.map((steer) =>
          steerIds.includes(steer.id) ? { ...steer, sentAtMs: sampleNow } : steer,
        )
      started.add(requestId)
      return ok({ sessionId: `steers-chat-${[...started].indexOf(requestId) + 1}` })
    },
  }
}
