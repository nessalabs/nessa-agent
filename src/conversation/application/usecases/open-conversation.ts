import { conversation, type ConversationSelection } from "../../model"
import type { LocalTabs } from "../local-tabs"
import { takeConversationId } from "../internal"

export function openConversation(
  tabs: LocalTabs,
  selection?: ConversationSelection,
): LocalTabs {
  const next = takeConversationId(tabs)
  return {
    ...next.tabs,
    conversations: [...next.tabs.conversations, { ...conversation(next.id), selection }],
    activeId: next.id,
  }
}
