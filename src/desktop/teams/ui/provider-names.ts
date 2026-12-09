import { agentForProvider, providerLabel } from "../../model/composer-options"
import { agentName } from "../../workspace/model/workspace-index"
import type { KeyProvider } from "../model/model-keys"

export const providerName = (provider: KeyProvider): string => providerLabel(provider)

export function chatsOf(provider: KeyProvider): { agent: string; words: string } {
  const agent = agentForProvider(provider) ?? ""
  return { agent, words: agent ? `${agentName(agent)} chats` : "Team chats" }
}
