import {
  googleSearchTemplate,
  parseBrowserInput,
  searchUrl,
  siteOf,
} from "../../browser/browser-address"
import { addressRows } from "../../browser/address-rows"
import type { Visit } from "../../browser/browser-everyday"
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
  | { readonly kind: "ask"; readonly query: string }
  | { readonly kind: "visit"; readonly url: string; readonly title: string }

export const newTabChatLimit = 6
export const newTabTerminalLimit = 4

export function newTabRows(
  sessions: readonly SessionSummary[],
  {
    channel,
    lead,
    query,
    models,
    terminals = [],
    template = googleSearchTemplate,
    visits = [],
  }: {
    channel: string
    lead: string | undefined
    query: string
    models: readonly ComposerModel[]
    terminals?: readonly TerminalEntry[]
    template?: string
    visits?: readonly Visit[]
  },
): NewTabRow[] {
  const parsed = parseBrowserInput(query, template)
  if (parsed.kind === "empty") return []
  const address = addressRows(query, { template, visits })
  const first =
    parsed.kind === "invalid" ? [] : address.filter((row) => row.kind !== "visit")
  const sites = address.filter((row) => row.kind === "visit")
  if (parsed.kind === "site") return [...first, ...sites]
  const text = query.trim()
  const needle = text.toLowerCase()
  const chats = chatsGroups(sessions, {
    project: channel,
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
        entry.channelId === channel &&
        entry.kind === "shell" &&
        entry.title.toLowerCase().includes(needle),
    )
    .sort((a, b) => b.startedAtMs - a.startedAtMs)
    .slice(0, newTabTerminalLimit)
    .map((entry): NewTabRow => ({ kind: "terminal", terminalId: entry.id }))
  return [...first, ...chats, ...matchingTerminals, ...sites]
}
