export const tabMethod = "window.openTab"

export const tabKinds = [
  "page",
  "session",
  "artifact",
  "view",
  "browser",
  "terminal",
  "artifacts",
  "sessions",
  "newSession",
] as const

export type TabKind = (typeof tabKinds)[number]

export type TabFailure =
  | { readonly kind: "notLoaded" }
  | { readonly kind: "terminalFailed"; readonly error: unknown }

export type TabOutcome = { readonly kind: "opened" } | TabFailure

export type TabAsk =
  | { readonly kind: "page"; readonly url: string }
  | { readonly kind: "session"; readonly sessionId: string }
  | { readonly kind: "artifact"; readonly sessionId: string; readonly artifactId: string }
  | { readonly kind: "view"; readonly at: string; readonly title: string }
  | { readonly kind: "browser" | "artifacts" | "sessions" }
  | { readonly kind: "terminal" }
  | { readonly kind: "newSession" }

export type AskedFrom =
  | { readonly kind: "home" }
  | { readonly kind: "pane" }
  | { readonly kind: "focus"; readonly view: string }
  | { readonly kind: "tab"; readonly at: string | null }
  | { readonly kind: "newTab"; readonly tab: string }

export interface AppTabAsked<Tab = TabAsk> {
  readonly appId: string
  readonly tab: Tab
  readonly inView: AskedFrom | null
}

const fieldsOf: Readonly<Record<TabKind, readonly string[]>> = {
  page: ["url"],
  session: ["sessionId"],
  artifact: ["sessionId", "artifactId"],
  view: ["at", "title"],
  browser: [],
  terminal: [],
  artifacts: [],
  sessions: [],
  newSession: [],
}

const isKind = (kind: unknown): kind is TabKind => tabKinds.some((each) => each === kind)

export function tabAskOf(params: unknown): TabAsk | undefined {
  if (!params || typeof params !== "object") return undefined
  const { kind, ...rest } = params as Record<string, unknown>
  if (!isKind(kind)) return undefined
  const given = Object.entries(rest).filter(([, value]) => value !== undefined)
  const fields = fieldsOf[kind]
  if (
    given.length !== fields.length ||
    !given.every(
      ([name, value]) =>
        fields.includes(name) && typeof value === "string" && value.length > 0,
    )
  )
    return undefined
  const ask = { kind, ...rest } as TabAsk
  if (ask.kind !== "page") return ask
  const url = webPage(ask.url)
  return url === undefined ? undefined : { kind: "page", url }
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
      return { title, detail: "What it asked for isn’t in its own project." }
    case "app_tabs_not_drawn":
      return {
        title,
        detail: "Tabs show only in the Issues layout. You can change it in Settings.",
      }
    case "app_tab_not_loaded":
      return { title, detail: "What it asked for hasn’t loaded here yet. Try again." }
    case "not_allowed":
      return { title, detail: "It isn’t allowed to open that kind of tab." }
    case "app_unavailable":
      return { title, detail: "It is no longer allowed to run." }
    default:
      return { title, detail: "Nessa couldn’t check if it may. Try again." }
  }
}
