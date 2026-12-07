import { useSyncExternalStore } from "react"
import { agentChoices, subscribeAgents, type AgentChoice } from "../model/onboarding"

/** The described agents, read again each time the gateway's description changes. */
export function useDescribedAgents(): readonly AgentChoice[] {
  return useSyncExternalStore(subscribeAgents, agentChoices, agentChoices)
}
