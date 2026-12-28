import { conversation } from "../../model"
import type { LocalTabs } from "../local-tabs"
import { takeConversationId } from "../internal"
import { UNTITLED } from "../queries/roster"

export function openListed(
  tabs: LocalTabs,
  listed: { serverConversationId: string; title: string | null },
  { activate = true }: { activate?: boolean } = {},
): LocalTabs {
  const open = tabs.conversations.find(
    (item) => item.serverConversationId === listed.serverConversationId,
  )
  if (open) return activate ? { ...tabs, activeId: open.id } : tabs
  const next = takeConversationId(tabs)
  const reopened = conversation(next.id)
  return {
    ...next.tabs,
    conversations: [
      ...next.tabs.conversations,
      {
        ...reopened,
        title: listed.title ?? UNTITLED,
        serverConversationId: listed.serverConversationId,
        serverReady: true,
      },
    ],
    activeId: activate ? next.id : tabs.activeId,
  }
}
