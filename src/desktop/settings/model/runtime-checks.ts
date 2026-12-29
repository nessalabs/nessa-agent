import type { HeldRuntimes, RuntimeStamp } from "../../workspace/model/agent-runtimes"
import { heldStamp, reaches } from "../../workspace/model/agent-runtimes"

export interface RuntimeChecks {
  readonly asking: ReadonlyMap<string, string>
  readonly waiting: ReadonlyMap<string, RuntimeStamp>
  readonly updates: ReadonlySet<string>
}

export const noChecks: RuntimeChecks = {
  asking: new Map(),
  waiting: new Map(),
  updates: new Set(),
}

export function isChecking(checks: RuntimeChecks, agent: string): boolean {
  return checks.asking.has(agent) || checks.waiting.has(agent)
}

export function isUpdating(checks: RuntimeChecks, agent: string): boolean {
  return checks.updates.has(agent) && isChecking(checks, agent)
}

export function asked(
  checks: RuntimeChecks,
  agents: readonly string[],
  held: HeldRuntimes,
  update = false,
): RuntimeChecks {
  const asking = new Map(checks.asking)
  const updates = new Set(checks.updates)
  for (const agent of agents) {
    asking.set(agent, held.gatewayEpoch)
    if (update) updates.add(agent)
    else updates.delete(agent)
  }
  return { asking, waiting: checks.waiting, updates }
}

export function unasked(checks: RuntimeChecks, agents: readonly string[]): RuntimeChecks {
  const asking = new Map(checks.asking)
  for (const agent of agents) asking.delete(agent)
  return { ...checks, asking }
}

export function answered(
  checks: RuntimeChecks,
  gatewayEpoch: string,
  generations: readonly { readonly agent: string; readonly generation: number }[],
  held: HeldRuntimes,
): RuntimeChecks {
  const asking = new Map(checks.asking)
  const waiting = new Map(checks.waiting)
  for (const { agent, generation } of generations) {
    const askedIn = asking.get(agent)
    asking.delete(agent)
    const target = { gatewayEpoch, generation, settled: true }
    const now = heldStamp(held, agent)
    const take =
      gatewayEpoch === held.gatewayEpoch
        ? !reaches(now, target)
        : askedIn === held.gatewayEpoch
    if (take) waiting.set(agent, target)
    else waiting.delete(agent)
  }
  return { ...checks, asking, waiting }
}

export function settled(checks: RuntimeChecks, held: HeldRuntimes): RuntimeChecks {
  let waiting: Map<string, RuntimeStamp> | undefined
  for (const [agent, target] of checks.waiting) {
    if (
      target.gatewayEpoch === held.gatewayEpoch &&
      !reaches(heldStamp(held, agent), target)
    )
      continue
    waiting ??= new Map(checks.waiting)
    waiting.delete(agent)
  }
  return waiting ? { ...checks, waiting } : checks
}
