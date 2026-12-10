import type { HeldRuntimes, RuntimeStamp } from "../../workspace/model/agent-runtimes"
import { heldStamp } from "../../workspace/model/agent-runtimes"

export interface RuntimeChecks {
  readonly asking: ReadonlyMap<string, string>
  readonly waiting: ReadonlyMap<string, RuntimeStamp>
}

export const noChecks: RuntimeChecks = { asking: new Map(), waiting: new Map() }

export function isChecking(checks: RuntimeChecks, agent: string): boolean {
  return checks.asking.has(agent) || checks.waiting.has(agent)
}

export function asked(
  checks: RuntimeChecks,
  agents: readonly string[],
  held: HeldRuntimes,
): RuntimeChecks {
  const asking = new Map(checks.asking)
  for (const agent of agents) asking.set(agent, held.gatewayEpoch)
  return { asking, waiting: checks.waiting }
}

export function refused(checks: RuntimeChecks, agents: readonly string[]): RuntimeChecks {
  const asking = new Map(checks.asking)
  for (const agent of agents) asking.delete(agent)
  return { asking, waiting: checks.waiting }
}

function met(target: RuntimeStamp, now: RuntimeStamp | undefined): boolean {
  return now !== undefined && now.gatewayEpoch === target.gatewayEpoch
    ? now.generation >= target.generation
    : false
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
    const target = { gatewayEpoch, generation }
    const now = heldStamp(held, agent)
    const take =
      gatewayEpoch === held.gatewayEpoch
        ? !met(target, now)
        : askedIn === held.gatewayEpoch
    if (take) waiting.set(agent, target)
    else waiting.delete(agent)
  }
  return { asking, waiting }
}

export function settled(checks: RuntimeChecks, held: HeldRuntimes): RuntimeChecks {
  let waiting: Map<string, RuntimeStamp> | undefined
  for (const [agent, target] of checks.waiting) {
    if (target.gatewayEpoch === held.gatewayEpoch && !met(target, heldStamp(held, agent)))
      continue
    waiting ??= new Map(checks.waiting)
    waiting.delete(agent)
  }
  return waiting ? { asking: checks.asking, waiting } : checks
}
