import {
  googleSearchTemplate,
  parseBrowserInput,
  searchUrl,
  siteOf,
} from "../../browser/browser-address"
import type { SessionSummary } from "../../workspace/model/workspace-index"
import type { TerminalEntry } from "../../workspace/model/terminal"
import type { ComposerModel } from "../../model/composer-options"
import { chatsGroups } from "./project-chats"

export { searchUrl, siteOf }

export type NewTabRow =
  | { readonly kind: "chat"; readonly sessionId: string }
  | { readonly kind: "terminal"; readonly terminalId: string }
  | { readonly kind: "site"; readonly url: string }
  | { readonly kind: "search"; readonly query: string; readonly url: string }

export const newTabChatLimit = 6
export const newTabTerminalLimit = 4

export function newTabRows(
  sessions: readonly SessionSummary[],
  {
    project,
    lead,
    query,
    models,
    terminals = [],
    template = googleSearchTemplate,
  }: {
    project: string
    lead: string | undefined
    query: string
    models: readonly ComposerModel[]
    terminals?: readonly TerminalEntry[]
    template?: string
  },
): NewTabRow[] {
  const parsed = parseBrowserInput(query, template)
  if (parsed.kind === "empty") return []
  if (parsed.kind === "site") return [{ kind: "site", url: parsed.url }]
  const text = query.trim()
  const needle = text.toLowerCase()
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
  const matchingTerminals = terminals
    .filter(
      (entry) =>
        entry.channelId === project &&
        entry.kind === "shell" &&
        entry.title.toLowerCase().includes(needle),
    )
    .sort((a, b) => b.startedAtMs - a.startedAtMs)
    .slice(0, newTabTerminalLimit)
    .map((entry): NewTabRow => ({ kind: "terminal", terminalId: entry.id }))
  const matches = [...chats, ...matchingTerminals]
  if (parsed.kind === "invalid") return matches
  return [...matches, { kind: "search", query: parsed.query, url: parsed.url }]
}
