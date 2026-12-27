import { conversation, conversationHistoryEmpty } from "../model"
import type { LocalTabs } from "./local-tabs"
import { takeConversationId } from "./internal"

export type SavedConversationTab = { conversationId: string; title?: string }
export type SavedConversationTabs = {
  tabs: SavedConversationTab[]
  activeConversationId?: string
}

const conversationIdPattern =
  /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

function validId(value: unknown): value is string {
  return typeof value === "string" && conversationIdPattern.test(value)
}

export function parseConversationTabSnapshot(
  value: unknown,
): SavedConversationTabs | null {
  if (!value || typeof value !== "object" || Array.isArray(value)) return null
  const input = value as Record<string, unknown>
  if (!Array.isArray(input.tabs)) return null
  const seen = new Set<string>()
  const tabs: SavedConversationTab[] = []
  for (const raw of input.tabs) {
    if (tabs.length === 64) break
    if (!raw || typeof raw !== "object" || Array.isArray(raw)) continue
    const item = raw as Record<string, unknown>
    if (!validId(item.conversationId) || seen.has(item.conversationId)) continue
    seen.add(item.conversationId)
    const title = typeof item.title === "string" ? item.title.trim().slice(0, 120) : ""
    tabs.push({ conversationId: item.conversationId, ...(title ? { title } : {}) })
  }
  if (!tabs.length) return null
  const active = validId(input.activeConversationId)
    ? input.activeConversationId
    : undefined
  return {
    tabs,
    ...(active && seen.has(active) ? { activeConversationId: active } : {}),
  }
}

function knownEmpty(item: LocalTabs["conversations"][number]): boolean {
  return conversationHistoryEmpty(item) && item.draft.length === 0
}

export function conversationTabSnapshot(tabs: LocalTabs): SavedConversationTabs {
  const saved = tabs.conversations.slice(0, 64).flatMap((item) =>
    item.serverConversationId && !knownEmpty(item) && item.readError !== "deleted"
      ? [
          {
            conversationId: item.serverConversationId,
            ...(item.titleEdited ? { title: item.title } : {}),
          },
        ]
      : [],
  )
  const active = tabs.conversations.find(
    (item) => item.id === tabs.activeId,
  )?.serverConversationId
  return {
    tabs: saved,
    ...(active && saved.some((item) => item.conversationId === active)
      ? { activeConversationId: active }
      : {}),
  }
}

export function restoreConversationTabs(
  current: LocalTabs,
  input: SavedConversationTabs,
): LocalTabs {
  let allocated = current
  const restored: (SavedConversationTab | undefined)[] = input.tabs.length
    ? input.tabs
    : [undefined]
  const conversations = restored.map((item) => {
    const next = takeConversationId(allocated)
    allocated = next.tabs
    return {
      ...conversation(next.id),
      ...(item
        ? {
            ...(item.title ? { title: item.title, titleEdited: true as const } : {}),
            serverConversationId: item.conversationId,
            serverReady: true,
          }
        : {}),
    }
  })
  const active =
    conversations.find(
      (item) => item.serverConversationId === input.activeConversationId,
    ) ?? conversations[0]
  return {
    ...allocated,
    conversations,
    activeId: active.id,
  }
}
