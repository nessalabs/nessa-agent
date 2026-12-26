/**
 * The one owner of how browser input becomes a web address or a default-engine
 * search. Both the browser address bar and the New tab search field read here
 * so they agree on what opens a site, what searches Google, and what is refused.
 */

export const googleSearchTemplate = "https://www.google.com/search?q=%s"
const local = /^(?:localhost|127\.0\.0\.1|\[::1\])(?=[:/?#]|$)/i
const hostPort = /^[^/:?#@\s]+\.[^/:?#@\s]+:\d+(?=[/?#]|$)/u
const explicitScheme = /^[a-z][a-z\d+.-]*:/i
const domain = /^(?:[a-z\d](?:[a-z\d-]*[a-z\d])?\.)+[a-z]{2,}(?::\d+)?(?:[/?#]\S*)?$/i
const ipv4 = /^(?:\d{1,3}\.){3}\d{1,3}(?::\d+)?(?:[/?#]\S*)?$/

export type ParsedBrowserInput =
  | { readonly kind: "empty" }
  | { readonly kind: "site"; readonly url: string }
  | { readonly kind: "search"; readonly query: string; readonly url: string }
  | { readonly kind: "invalid" }

export function validHttpUrl(candidate: string): string | null {
  if (!URL.canParse(candidate)) return null
  const url = new URL(candidate)
  if (
    !["http:", "https:"].includes(url.protocol) ||
    !url.hostname ||
    url.username ||
    url.password
  )
    return null
  return url.href
}

const maxQueryBytes = 2000

function queryBytes(text: string): number {
  return new TextEncoder().encode(text).length
}

function encodeSearchQuery(query: string): string {
  return encodeURIComponent(query).replace(
    /[!'()*]/g,
    (character) => `%${character.charCodeAt(0).toString(16).toUpperCase()}`,
  )
}

export function searchUrl(query: string, template = googleSearchTemplate): string {
  return template.replace("%s", encodeSearchQuery(query.trim()))
}

function asSearch(input: string, template: string): ParsedBrowserInput {
  if (queryBytes(input) > maxQueryBytes) return { kind: "invalid" }
  return { kind: "search", query: input, url: searchUrl(input, template) }
}

export function customSearchTemplate(template: string): string | null {
  const value = template.trim()
  if (value.split("%s").length !== 2) return null
  return validHttpUrl(value.replace("%s", "n")) ? value : null
}

export function parseBrowserInput(
  text: string,
  template = googleSearchTemplate,
): ParsedBrowserInput {
  const input = text.trim()
  if (!input) return { kind: "empty" }
  if (/\s/.test(input)) return asSearch(input, template)

  const isLocal = local.test(input)
  const isHostPort = !isLocal && hostPort.test(input)
  const isExplicit = !isLocal && !isHostPort && explicitScheme.test(input)
  if (isLocal || isHostPort || isExplicit) {
    const candidate = isLocal
      ? "http://" + input
      : isExplicit
        ? input
        : "https://" + input
    const url = validHttpUrl(candidate)
    return url ? { kind: "site", url } : { kind: "invalid" }
  }

  if (domain.test(input) || ipv4.test(input)) {
    const url = validHttpUrl("https://" + input)
    if (url) return { kind: "site", url }
  }

  return asSearch(input, template)
}

export function isLoopback(url: string): boolean {
  return (
    URL.canParse(url) &&
    ["localhost", "127.0.0.1", "[::1]"].includes(new URL(url).hostname)
  )
}

export function siteOf(text: string): string | null {
  const parsed = parseBrowserInput(text)
  return parsed.kind === "site" ? parsed.url : null
}

export function browserAddress(text: string, template = googleSearchTemplate): string {
  const parsed = parseBrowserInput(text, template)
  switch (parsed.kind) {
    case "site":
    case "search":
      return parsed.url
    case "empty":
      throw Error("Enter a web address or search")
    case "invalid":
      if (queryBytes(text.trim()) > maxQueryBytes) throw Error("That search is too long")
      throw Error("Enter an HTTP or HTTPS address")
  }
}

export function hostPath(url: string): string {
  if (!URL.canParse(url)) return url
  const at = new URL(url)
  const path = at.pathname === "/" ? "" : at.pathname
  return `${at.host.replace(/^www\./, "")}${path}`
}
