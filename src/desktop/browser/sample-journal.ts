type Entry = { id: string; url: string; title: string; at: number }

const minute = 60_000

const seeds: readonly (readonly [string, string, number])[] = [
  [
    "https://github.com/nessalabs/nessa-agent/pulls",
    "Pull requests · nessalabs/nessa-agent",
    4,
  ],
  [
    "https://github.com/nessalabs/nessa-agent/issues/2439?q=is%3Aopen+label%3Adesktop+label%3Abrowser+sort%3Aupdated-desc",
    "The browser's address box keeps a very long page title clear of Downloads and Private browsing at every window width · Issue 2439",
    8,
  ],
  ["https://docs.nessalabs.com/guides/projects", "Projects · Nessa Docs", 12],
  ["https://nessalabs.com/", "Nessa", 25],
  ["https://www.youtube.com/", "YouTube", 48],
  ["https://x.com/home", "Home / X", 70],
  ["https://news.ycombinator.com/", "Hacker News", 95],
  [
    "https://developer.apple.com/documentation/webkit",
    "WebKit | Apple Developer Documentation",
    180,
  ],
  ["https://www.figma.com/files/recents", "Recents – Figma", 240],
  ["https://github.com/nessalabs/nessa_ui", "nessalabs/nessa_ui", 320],
  [
    "https://react.dev/reference/react/useSyncExternalStore",
    "useSyncExternalStore – React",
    600,
  ],
]

const sampleColors: ReadonlyMap<string, string> = new Map([
  ["github.com", "#0d1117"],
  ["docs.nessalabs.com", "#ffffff"],
  ["nessalabs.com", "#101012"],
  ["www.youtube.com", "#0f0f0f"],
  ["x.com", "#000000"],
  ["news.ycombinator.com", "#ff6600"],
  ["developer.apple.com", "#f5f5f7"],
  ["www.figma.com", "#ffffff"],
  ["react.dev", "#23272f"],
])

export function samplePageColor(url: string): string {
  const host = URL.canParse(url) ? new URL(url).host : ""
  return sampleColors.get(host) ?? "#ffffff"
}

const historyEvent = "nessa://browser-history"

export function sampleBrowserJournal(now: () => number) {
  const start = now()
  let entries: Entry[] = seeds.map(([url, title, ago], index) => ({
    id: `sample-visit-${index}`,
    url,
    title,
    at: start - ago * minute,
  }))
  let next = entries.length
  const listeners = new Set<() => void>()
  const changed = () => {
    for (const listener of [...listeners]) listener()
  }
  const matching = (query: string) => {
    const needle = query.trim().toLowerCase()
    const newest = [...entries].sort((a, b) => b.at - a.at)
    return needle
      ? newest.filter(
          (entry) =>
            entry.url.toLowerCase().includes(needle) ||
            entry.title.toLowerCase().includes(needle),
        )
      : newest
  }
  const answer = (query: Record<string, unknown>): unknown => {
    const text = typeof query.query === "string" ? query.query : ""
    switch (query.kind) {
      case "search": {
        const found = matching(text)
        return {
          kind: "history",
          visits: found.slice(0, 6).map(({ url, title }) => ({ url, title })),
          omitted: Math.max(found.length - 6, 0),
        }
      }
      case "historyList": {
        const found = matching(text)
        const before = typeof query.before === "string" ? query.before : null
        const from = before ? found.findIndex((entry) => entry.id === before) + 1 : 0
        return {
          kind: "visits",
          rows: found.slice(from, from + 50),
          more: found.length > from + 50,
        }
      }
      case "visit": {
        const url = typeof query.url === "string" ? query.url : ""
        if (!url) return null
        const title = typeof query.title === "string" ? query.title : ""
        entries = [
          { id: `sample-visit-${next++}`, url, title, at: now() },
          ...entries.filter((entry) => entry.url !== url),
        ]
        changed()
        return null
      }
      case "forgetVisit":
        entries = entries.filter((entry) => entry.id !== query.id)
        changed()
        return null
      case "clearHistory":
        entries = []
        changed()
        return null
      default:
        return null
    }
  }
  const listen = (name: string, handler: (payload: unknown) => void) => {
    if (name !== historyEvent) return () => undefined
    const listener = () => handler(null)
    listeners.add(listener)
    return () => {
      listeners.delete(listener)
    }
  }
  return { answer, listen }
}
