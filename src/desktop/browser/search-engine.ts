import { storedPreference } from "../adapters/stored-preference"
import { customSearchTemplate, googleSearchTemplate } from "./browser-address"

export const searchEngines = [
  { id: "google", label: "Google", template: googleSearchTemplate },
  { id: "bing", label: "Bing", template: "https://www.bing.com/search?q=%s" },
  {
    id: "duckduckgo",
    label: "DuckDuckGo",
    template: "https://duckduckgo.com/?q=%s",
  },
] as const

export type BuiltInSearchId = (typeof searchEngines)[number]["id"]

export type SearchEngine =
  { readonly id: BuiltInSearchId } | { readonly id: "custom"; readonly template: string }

const google: SearchEngine = { id: "google" }

export function templateOf(engine: SearchEngine): string {
  if (engine.id === "custom") return engine.template
  return (
    searchEngines.find((entry) => entry.id === engine.id)?.template ??
    googleSearchTemplate
  )
}

export function engineLabel(engine: SearchEngine): string {
  if (engine.id === "custom") return "Web"
  return searchEngines.find((entry) => entry.id === engine.id)?.label ?? "Web"
}

export function parseSearchEngine(stored: unknown): SearchEngine {
  const text = typeof stored === "string" ? stored : null
  if (!text) return google
  let value: unknown
  try {
    value = JSON.parse(text)
  } catch {
    return google
  }
  if (!value || typeof value !== "object") return google
  const id = (value as { id?: unknown }).id
  if (id === "google" || id === "bing" || id === "duckduckgo") return { id }
  if (id === "custom") {
    const template = customSearchTemplate(
      String((value as { template?: unknown }).template ?? ""),
    )
    if (template) return { id: "custom", template }
  }
  return google
}

export const searchEnginePreference = storedPreference<SearchEngine>({
  key: "nessa.browser-search",
  event: "nessa:browser-search",
  parse: parseSearchEngine,
  serialize: (engine) => JSON.stringify(engine),
})

export function useSearchEngine() {
  return searchEnginePreference.usePreference()
}
