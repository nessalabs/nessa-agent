import { useSyncExternalStore } from "react"
import { agentChoices, subscribeAgents, type AgentChoice } from "../model/onboarding"

export function useDescribedAgents(): readonly AgentChoice[] {
  return useSyncExternalStore(subscribeAgents, agentChoices, agentChoices)
}
