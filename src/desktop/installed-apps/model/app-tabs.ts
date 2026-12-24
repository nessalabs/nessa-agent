export const tabMethod = "window.openTab"

export const tabKinds = ["page", "chat"] as const

export type TabKind = (typeof tabKinds)[number]

export type TabAsk =
  | { readonly kind: "page"; readonly url: string }
  | { readonly kind: "chat"; readonly conversationId: string }

export function tabAskOf(params: unknown): TabAsk | undefined {
  if (!params || typeof params !== "object") return undefined
  const { kind, url, conversationId, ...others } = params as Record<string, unknown>
  if (Object.keys(others).length > 0) return undefined
  if (kind === "page" && conversationId === undefined && typeof url === "string") {
    const page = webPage(url)
    return page === undefined ? undefined : { kind, url: page }
  }
  if (
    kind === "chat" &&
    url === undefined &&
    typeof conversationId === "string" &&
    conversationId.length > 0
  )
    return { kind, conversationId }
  return undefined
}

function webPage(url: string): string | undefined {
  try {
    const page = new URL(url)
    return (page.protocol === "https:" || page.protocol === "http:") &&
      page.username === "" &&
      page.password === ""
      ? page.href
      : undefined
  } catch {
    return undefined
  }
}

export function tabKindsOf(result: unknown): readonly TabKind[] | undefined {
  const opens = (result as { opens?: unknown } | null | undefined)?.opens
  if (!Array.isArray(opens)) return undefined
  return tabKinds.filter((kind) => opens.includes(kind))
}

export interface RefusalWords {
  readonly title: string
  readonly detail: string
}

export function refusalWords(app: string, code: string): RefusalWords {
  const title = `${app} couldn’t open a tab`
  switch (code) {
    case "plugin_tabs_off":
      return {
        title,
        detail:
          "It isn’t allowed to open tabs. You can turn that on in Settings › Plugins.",
      }
    case "plugin_tab_not_its_own":
      return { title, detail: "The chat it asked for isn’t in its own project." }
    case "app_tabs_not_drawn":
      return {
        title,
        detail: "Tabs show only in the Issues layout. You can change it in Settings.",
      }
    case "app_tab_not_loaded":
      return { title, detail: "That chat hasn’t loaded here yet. Try again." }
    case "not_allowed":
      return { title, detail: "It isn’t allowed to open that kind of tab." }
    case "app_unavailable":
      return { title, detail: "It is no longer allowed to run." }
    default:
      return { title, detail: "Nessa couldn’t check if it may. Try again." }
  }
}
