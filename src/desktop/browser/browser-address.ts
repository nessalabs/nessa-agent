/**
 * The one owner of how browser input becomes a web address or a default-engine
 * search. Both the browser address bar and the New tab search field read here
 * so they agree on what opens a site, what searches Google, and what is refused.
 */

const defaultSearchPrefix = "https://www.google.com/search?q="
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

function validHttpUrl(candidate: string): string | null {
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

export function searchUrl(query: string): string {
  return `${defaultSearchPrefix}${encodeURIComponent(query.trim())}`
}

export function parseBrowserInput(text: string): ParsedBrowserInput {
  const input = text.trim()
  if (!input) return { kind: "empty" }
  if (/\s/.test(input)) return { kind: "search", query: input, url: searchUrl(input) }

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

  return { kind: "search", query: input, url: searchUrl(input) }
}

export function siteOf(text: string): string | null {
  const parsed = parseBrowserInput(text)
  return parsed.kind === "site" ? parsed.url : null
}

export function browserAddress(text: string): string {
  const parsed = parseBrowserInput(text)
  switch (parsed.kind) {
    case "site":
    case "search":
      return parsed.url
    case "empty":
      throw Error("Enter a web address or search")
    case "invalid":
      throw Error("Enter an HTTP or HTTPS address")
  }
}
