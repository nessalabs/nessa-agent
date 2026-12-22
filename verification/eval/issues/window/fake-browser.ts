import type { Page } from "playwright"

export async function installFakeBrowser(
  page: Page,
  { loadMs = 0 }: { loadMs?: number } = {},
): Promise<void> {
  await page.evaluate((loadMs) => {
    const pages = new Map<string, { url: string; audible: boolean }>()
    const shots: string[] = []
    const calls: Array<{ key: string; kind: string; full?: boolean; shown?: boolean }> =
      []
    const hostOf = (url: string) => {
      try {
        return new URL(url).hostname
      } catch {
        return url
      }
    }
    const picture = (url: string) => {
      const canvas = document.createElement("canvas")
      canvas.width = 480
      canvas.height = 300
      const pen = canvas.getContext("2d")
      if (pen) {
        pen.fillStyle = "#e0e8f8"
        pen.fillRect(0, 0, 480, 300)
        pen.fillStyle = "#1d3557"
        pen.fillText(hostOf(url), 32, 120)
      }
      return canvas.toDataURL("image/png")
    }
    const answer = (
      each: { url: string; audible: boolean },
      snapshot: string | null = null,
    ) => ({
      url: each.url,
      favicon: null,
      faviconSettled: true,
      title: each.url ? `Page at ${hostOf(each.url)}` : null,
      audible: each.audible,
      snapshot,
      canGoBack: false,
      canGoForward: false,
    })
    const win = window as unknown as Record<string, unknown>
    win.__fakeBrowserShots = shots
    win.__fakeBrowserCalls = calls
    win.__fakeBrowserSet = (host: string, patch: { url?: string; audible?: boolean }) => {
      for (const each of pages.values())
        if (hostOf(each.url) === host) Object.assign(each, patch)
    }
    win.__fakeBrowser = (
      key: string,
      action: { kind: string; url?: string; full?: boolean; bounds?: unknown },
    ) => {
      const each = pages.get(key) ?? { url: "", audible: false }
      pages.set(key, each)
      if (action.kind === "snapshot")
        calls.push({ key, kind: "snapshot", full: action.full === true })
      if (action.kind === "place")
        calls.push({ key, kind: "place", shown: action.bounds != null })
      switch (action.kind) {
        case "show":
        case "navigate":
          each.url = action.url ?? each.url
          return loadMs === 0
            ? Promise.resolve(answer(each))
            : new Promise((done) => setTimeout(() => done(answer(each)), loadMs))
        case "snapshot":
          shots.push(each.url)
          return Promise.resolve(answer(each, picture(each.url)))
        case "close":
          pages.delete(key)
          return Promise.resolve(null)
        case "place":
          return Promise.resolve(null)
        default:
          return Promise.resolve(answer(each))
      }
    }
  }, loadMs)
}
