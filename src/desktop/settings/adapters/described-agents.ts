import {
  learnAgentsFrom,
  type DescribingClient,
} from "../../../onboarding/adapters/agents"
import {
  createAgentDescriptions,
  windowAgents,
  type AgentDescriptions,
  type DescribedStamp,
} from "../../../onboarding/model/onboarding"
import { LOCAL_GATEWAY_ID } from "../../workspace"
import type { AgentDescriptionsOf } from "../ui/agent-runtimes-provider"

export interface DescribingGateways {
  entry(gatewayId: string): object | undefined
  onTopologyChange(listener: () => void): () => void
  followSource(
    gatewayId: string,
    attach: (source: {
      followClient(listener: (client: object) => void): () => void
      followListings(listener: (stamp: DescribedStamp) => void): () => void
    }) => () => void,
  ): () => void
}

export function describedAgentsByGateway(
  gateways: DescribingGateways,
  after: (ms: number, run: () => void) => () => void,
): AgentDescriptionsOf {
  const readers = new Map<string, { agents: AgentDescriptions; stop: () => void }>()
  gateways.onTopologyChange(() => {
    for (const [id, reader] of readers) {
      if (gateways.entry(id)) continue
      reader.stop()
      readers.delete(id)
    }
  })
  return (id) => {
    if (id === LOCAL_GATEWAY_ID) return windowAgents
    const held = readers.get(id)
    if (held) return held.agents
    const agents = createAgentDescriptions()
    const stop = learnAgentsFrom(
      (listener) =>
        gateways.followSource(id, (source) =>
          source.followClient((client) => listener(client as DescribingClient)),
        ),
      (listener) =>
        gateways.followSource(id, (source) => source.followListings(listener)),
      after,
      agents,
    )
    readers.set(id, { agents, stop })
    return agents
  }
}
