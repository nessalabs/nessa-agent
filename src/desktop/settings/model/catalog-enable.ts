import {
  supersedes,
  type AgentChoice,
  type DescribedStamp,
} from "../../../onboarding/model/onboarding"

export interface CatalogLaunch {
  readonly agent: string
  readonly program: string
  readonly arguments: readonly string[]
  readonly launchDigest: string
  readonly enabled: boolean
}

export type EnableFlow =
  | { readonly phase: "asking"; readonly pressedEpoch: string | undefined }
  | {
      readonly phase: "waiting"
      readonly pressedEpoch: string | undefined
      readonly target: DescribedStamp
    }

export type EnableFlows = ReadonlyMap<string, EnableFlow>

export const noEnables: EnableFlows = new Map()

export function catalogLaunches(
  choices: readonly AgentChoice[],
): readonly CatalogLaunch[] {
  return choices.flatMap((choice) => {
    const { kind, launch, enabled } = choice.description
    if (kind !== "standard-acp" || !launch) return []
    return [
      {
        agent: choice.id,
        program: launch.program,
        arguments: launch.arguments,
        launchDigest: launch.launchDigest,
        enabled: enabled === true,
      },
    ]
  })
}

export function isEnabling(flows: EnableFlows, agent: string): boolean {
  return flows.has(agent)
}

export function pressed(
  flows: EnableFlows,
  agent: string,
  held: DescribedStamp | undefined,
): EnableFlows {
  const next = new Map(flows)
  next.set(agent, { phase: "asking", pressedEpoch: held?.gatewayEpoch })
  return next
}

export function refused(flows: EnableFlows, agent: string): EnableFlows {
  if (!flows.has(agent)) return flows
  const next = new Map(flows)
  next.delete(agent)
  return next
}

export function seen(
  held: DescribedStamp | undefined,
  target: DescribedStamp,
  pressedEpoch: string | undefined,
): boolean {
  if (!held) return false
  if (held.gatewayEpoch === target.gatewayEpoch) return supersedes(target, held)
  return held.gatewayEpoch !== pressedEpoch
}

export function applied(
  flows: EnableFlows,
  agent: string,
  target: DescribedStamp,
  held: DescribedStamp | undefined,
): EnableFlows {
  const flow = flows.get(agent)
  if (!flow) return flows
  const next = new Map(flows)
  if (seen(held, target, flow.pressedEpoch)) next.delete(agent)
  else next.set(agent, { phase: "waiting", pressedEpoch: flow.pressedEpoch, target })
  return next
}

export function described(
  flows: EnableFlows,
  held: DescribedStamp | undefined,
): EnableFlows {
  let next: Map<string, EnableFlow> | undefined
  for (const [agent, flow] of flows) {
    if (flow.phase !== "waiting" || !seen(held, flow.target, flow.pressedEpoch)) continue
    next ??= new Map(flows)
    next.delete(agent)
  }
  return next ?? flows
}
