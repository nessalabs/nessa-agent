import type { Conversation, MessagePart } from "../../model"
import type { LocalTabs } from "../local-tabs"

export function takeConversationId(tabs: LocalTabs): {
  tabs: LocalTabs
  id: string
} {
  const taken = new Set(tabs.conversations.map((item) => item.id))
  let next = tabs.nextConversationId
  while (taken.has(`c${next}`)) next += 1
  return {
    tabs: { ...tabs, nextConversationId: next + 1 },
    id: `c${next}`,
  }
}

export function takeTurnId(tabs: LocalTabs): {
  tabs: LocalTabs
  id: string
} {
  const taken = new Set(
    tabs.conversations.flatMap((item) => item.turns.map((turn) => turn.id)),
  )
  let next = tabs.nextTurnId
  while (taken.has(`t${next}`)) next += 1
  return {
    tabs: { ...tabs, nextTurnId: next + 1 },
    id: `t${next}`,
  }
}

export function replaceConversation(tabs: LocalTabs, next: Conversation): LocalTabs {
  return {
    ...tabs,
    conversations: tabs.conversations.map((item) => (item.id === next.id ? next : item)),
  }
}

export function findConversation(tabs: LocalTabs, id: string): Conversation | undefined {
  return tabs.conversations.find((item) => item.id === id)
}

export function placedIds(part: MessagePart): string[] {
  if (part.type === "quote") return [part.id]
  return part.type === "file" ? [part.placementId] : []
}

export function takePlacementId(tabs: LocalTabs): { tabs: LocalTabs; id: string } {
  const taken = new Set(
    tabs.conversations.flatMap((conversation) =>
      [
        ...conversation.draft,
        ...conversation.turns.flatMap((turn) =>
          turn.from === "user" ? turn.content : [],
        ),
      ].flatMap(placedIds),
    ),
  )
  let next = tabs.nextPlacementId
  while (taken.has(`a${next}`)) next += 1
  return { tabs: { ...tabs, nextPlacementId: next + 1 }, id: `a${next}` }
}
