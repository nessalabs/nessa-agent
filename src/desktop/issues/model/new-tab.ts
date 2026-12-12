import {
  googleSearchTemplate,
  parseBrowserInput,
  searchUrl,
  siteOf,
} from "../../browser/browser-address"
import type { SessionSummary } from "../../workspace/model/workspace-index"
import type { ComposerModel } from "../../model/composer-options"
import { chatsGroups } from "./project-chats"

export { searchUrl, siteOf }

export type NewTabRow =
  | { readonly kind: "chat"; readonly sessionId: string }
  | { readonly kind: "site"; readonly url: string }
  | { readonly kind: "search"; readonly query: string; readonly url: string }

export const newTabChatLimit = 6

export function newTabRows(
  sessions: readonly SessionSummary[],
  {
    project,
    lead,
    query,
    models,
    template = googleSearchTemplate,
  }: {
    project: string
    lead: string | undefined
    query: string
    models: readonly ComposerModel[]
    template?: string
  },
): NewTabRow[] {
  const parsed = parseBrowserInput(query, template)
  if (parsed.kind === "empty") return []
  if (parsed.kind === "site") return [{ kind: "site", url: parsed.url }]
  const text = query.trim()
  const chats = chatsGroups(sessions, {
    project,
    lead,
    query: text,
    sort: "activity",
    models,
  })
    .flatMap((group) => group.sessions)
    .slice(0, newTabChatLimit)
    .map((session): NewTabRow => ({ kind: "chat", sessionId: session.id }))
  if (parsed.kind === "invalid") return chats
  return [...chats, { kind: "search", query: parsed.query, url: parsed.url }]
}
