import type { LocalTabs } from "../local-tabs"
import { closeConversation } from "./close-conversation"

export function forgetDeleted(tabs: LocalTabs, serverConversationId: string): LocalTabs {
  return tabs.conversations
    .filter((item) => item.serverConversationId === serverConversationId)
    .reduce((next, item) => closeConversation(next, item.id), tabs)
}
