import { conversation, type Conversation } from "../../model"
import type { ConversationSummary } from "../view"

export type RosterTarget =
  { tabId: string } | { serverConversationId: string; title: string | null }

export type RosterRow = {
  id: string
  title: string
  preview?: string
  target: RosterTarget
}

export const UNTITLED = "Conversation"

const UNNAMED_TAB = conversation("").title

export function rosterRows(
  tabs: readonly Conversation[],
  listed: readonly ConversationSummary[],
  leftOut: ReadonlySet<string>,
  query: string,
): RosterRow[] {
  const byServerId = new Map(
    tabs.flatMap((tab) =>
      tab.serverConversationId ? [[tab.serverConversationId, tab] as const] : [],
    ),
  )
  const listedIds = new Set(listed.map((row) => row.sessionId))
  const unlisted = tabs.flatMap((tab): RosterRow[] =>
    tab.serverConversationId &&
    tab.turns.length > 0 &&
    !listedIds.has(tab.serverConversationId) &&
    !leftOut.has(tab.serverConversationId) &&
    tab.readError !== "deleted"
      ? [
          {
            id: tab.serverConversationId,
            title: tab.titleEdited || tab.title !== UNNAMED_TAB ? tab.title : UNTITLED,
            target: { tabId: tab.id },
          },
        ]
      : [],
  )
  const rows: RosterRow[] = [
    ...unlisted,
    ...listed
      .filter((row) => !leftOut.has(row.sessionId))
      .map((row) => {
        const tab = byServerId.get(row.sessionId)
        return {
          id: row.sessionId,
          title: (tab?.titleEdited ? tab.title : row.title) ?? UNTITLED,
          preview: row.preview ?? undefined,
          target: tab
            ? { tabId: tab.id }
            : { serverConversationId: row.sessionId, title: row.title },
        }
      }),
  ]
  return rows.filter((row) => matchesRosterQuery(row, query))
}

export function rosterSelection(tabs: readonly Conversation[], activeId: string) {
  return tabs.find((tab) => tab.id === activeId)?.serverConversationId ?? null
}

export function matchesRosterQuery(
  row: { title: string; preview?: string },
  query: string,
) {
  const needle = query.trim().toLocaleLowerCase()
  if (needle === "") return true
  return [row.title, row.preview ?? ""].some((field) =>
    field.toLocaleLowerCase().includes(needle),
  )
}
