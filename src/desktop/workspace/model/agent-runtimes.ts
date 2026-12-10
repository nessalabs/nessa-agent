export interface GenerationStamped {
  readonly agent: string
  readonly generation: number
  readonly state: string
}

export interface HeldRuntimes<Status extends GenerationStamped = GenerationStamped> {
  readonly gatewayEpoch: string
  readonly statuses: readonly Status[]
}

export interface RuntimeStamp {
  readonly gatewayEpoch: string
  readonly generation: number
  readonly settled: boolean
}

function order(stamp: {
  readonly generation: number
  readonly settled: boolean
}): number {
  return stamp.generation * 2 + (stamp.settled ? 1 : 0)
}

function stampOf(status: GenerationStamped) {
  return { generation: status.generation, settled: status.state !== "resolving" }
}

export function reaches(now: RuntimeStamp | undefined, target: RuntimeStamp): boolean {
  return (
    now !== undefined &&
    now.gatewayEpoch === target.gatewayEpoch &&
    order(now) >= order(target)
  )
}

export function holdRuntimes<Status extends GenerationStamped>(
  held: HeldRuntimes<Status> | undefined,
  listed: HeldRuntimes<Status>,
): HeldRuntimes<Status> {
  if (!held || held.gatewayEpoch !== listed.gatewayEpoch) return listed
  const before = new Map(held.statuses.map((status) => [status.agent, status]))
  const statuses = listed.statuses.map((status) => {
    const kept = before.get(status.agent)
    return kept && order(stampOf(kept)) >= order(stampOf(status)) ? kept : status
  })
  const same =
    statuses.length === held.statuses.length &&
    statuses.every((status, index) => status === held.statuses[index])
  return same ? held : { gatewayEpoch: held.gatewayEpoch, statuses }
}

export function heldStamp(
  held: HeldRuntimes | undefined,
  agent: string,
): RuntimeStamp | undefined {
  const status = held?.statuses.find((each) => each.agent === agent)
  return held && status
    ? { gatewayEpoch: held.gatewayEpoch, ...stampOf(status) }
    : undefined
}
