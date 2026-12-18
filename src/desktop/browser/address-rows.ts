import { googleSearchTemplate, parseBrowserInput } from "./browser-address"
import type { Visit } from "./browser-everyday"

export type AddressRow =
  | { readonly kind: "site"; readonly url: string }
  | { readonly kind: "search"; readonly query: string; readonly url: string }
  | { readonly kind: "ask"; readonly query: string }
  | { readonly kind: "visit"; readonly url: string; readonly title: string }

export const addressVisitLimit = 6

export function addressRows(
  text: string,
  {
    template = googleSearchTemplate,
    visits = [],
    canAsk = true,
    skip = "",
  }: {
    template?: string
    visits?: readonly Visit[]
    canAsk?: boolean
    skip?: string
  } = {},
): AddressRow[] {
  const shown = (primary: string | null) =>
    visits
      .filter((visit) => visit.url !== primary && visit.url !== skip)
      .filter((visit, at, all) => all.findIndex((each) => each.url === visit.url) === at)
      .slice(0, addressVisitLimit)
      .map((visit): AddressRow => ({ kind: "visit", url: visit.url, title: visit.title }))
  const parsed = parseBrowserInput(text, template)
  if (parsed.kind === "empty") return shown(null)
  const query = text.trim()
  const ask: AddressRow[] = canAsk ? [{ kind: "ask", query }] : []
  if (parsed.kind === "invalid") return [...ask, ...shown(null)]
  const primary: AddressRow =
    parsed.kind === "site"
      ? { kind: "site", url: parsed.url }
      : { kind: "search", query: parsed.query, url: parsed.url }
  return [primary, ...ask, ...shown(parsed.kind === "site" ? parsed.url : null)]
}

const titleBreak = /\s+[·|–—-]\s+|\s+\/\s+/

function letters(text: string): string {
  return text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "")
}

function namesHost(site: string, host: string): boolean {
  const labels = host.split(".")
  const name = labels.length > 1 ? labels.at(-2) : labels[0]
  return name !== undefined && letters(site) !== "" && letters(site) === letters(name)
}

export function shownAddress(
  url: string,
  title: string | null,
): {
  host: string
  rest: string
} {
  const host = URL.canParse(url) ? new URL(url).host.replace(/^www\./, "") : url
  const label = title?.trim() ?? ""
  if (!label || label.toLowerCase() === host.toLowerCase()) return { host, rest: "" }
  const parts = label.split(titleBreak).filter(Boolean)
  const site = parts.at(-1) ?? label
  if (!namesHost(site, host)) return { host, rest: label }
  return { host: site, rest: parts.slice(0, -1).join(" / ") }
}
