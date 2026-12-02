import type { SessionSummary } from "../../workspace/model/workspace-index"
import { chatsGroups } from "./project-chats"

export type NewTabRow =
  | { readonly kind: "chat"; readonly sessionId: string }
  | { readonly kind: "site"; readonly url: string }
  | { readonly kind: "search"; readonly query: string; readonly url: string }

export const newTabChatLimit = 6

const scheme = /^https?:\/\//i
const local = /^(?:localhost|127\.0\.0\.1|\[::1\])(?::\d+)?(?:[/?#]|$)/i
const host = /^(?:[a-z\d](?:[a-z\d-]*[a-z\d])?\.)+[a-z]{2,}(?::\d+)?(?:[/?#]\S*)?$/i
const ipv4 = /^(?:\d{1,3}\.){3}\d{1,3}(?::\d+)?(?:[/?#]\S*)?$/

export function siteOf(query: string): string | null {
  const text = query.trim()
  if (!text || /\s/.test(text)) return null
  const candidate = scheme.test(text)
    ? text
    : local.test(text)
      ? `http://${text}`
      : host.test(text) || ipv4.test(text)
        ? `https://${text}`
        : null
  if (candidate === null || !URL.canParse(candidate)) return null
  return new URL(candidate).href
}

export function searchUrl(query: string): string {
  return `https://www.google.com/search?q=${encodeURIComponent(query.trim())}`
}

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
