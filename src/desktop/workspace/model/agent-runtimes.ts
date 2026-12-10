import type { AgentRuntimeStatus } from "@nessa/client"

export interface HeldRuntimes {
  readonly gatewayEpoch: string
  readonly statuses: readonly AgentRuntimeStatus[]
}

export interface RuntimeStamp {
  readonly gatewayEpoch: string
  readonly generation: number
}

export function holdRuntimes(
  held: HeldRuntimes | undefined,
  listed: HeldRuntimes,
): HeldRuntimes {
  if (!held || held.gatewayEpoch !== listed.gatewayEpoch) return listed
  const before = new Map(held.statuses.map((status) => [status.agent, status]))
  let changed = held.statuses.length !== listed.statuses.length
  const statuses = listed.statuses.map((status) => {
    const kept = before.get(status.agent)
    if (kept && kept.generation >= status.generation) return kept
    changed = true
    return status
  })
  if (!changed && statuses.every((status, index) => status === held.statuses[index]))
    return held
  return { gatewayEpoch: held.gatewayEpoch, statuses }
}

export function heldStamp(
  held: HeldRuntimes | undefined,
  agent: string,
): RuntimeStamp | undefined {
  const status = held?.statuses.find((each) => each.agent === agent)
  return held && status
    ? { gatewayEpoch: held.gatewayEpoch, generation: status.generation }
    : undefined
}
