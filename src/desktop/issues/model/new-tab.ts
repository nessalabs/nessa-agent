import { searchUrl, siteOf } from "../../browser/browser-address"
import type { SessionSummary } from "../../workspace/model/workspace-index"
import { chatsGroups } from "./project-chats"

export { searchUrl, siteOf }

export type NewTabRow =
  | { readonly kind: "chat"; readonly sessionId: string }
  | { readonly kind: "site"; readonly url: string }
  | { readonly kind: "search"; readonly query: string; readonly url: string }

export const newTabChatLimit = 6

export function newTabRows(
  sessions: readonly SessionSummary[],
  { project, lead, query }: { project: string; lead: string | undefined; query: string },
): NewTabRow[] {
  const text = query.trim()
  if (!text) return []
  const site = siteOf(text)
  if (site !== null) return [{ kind: "site", url: site }]
  const chats = chatsGroups(sessions, { project, lead, query: text, sort: "activity" })
    .flatMap((group) => group.sessions)
    .slice(0, newTabChatLimit)
    .map((session): NewTabRow => ({ kind: "chat", sessionId: session.id }))
  return [...chats, { kind: "search", query: text, url: searchUrl(text) }]
}
