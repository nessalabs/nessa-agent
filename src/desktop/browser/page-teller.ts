import { browserPageBounds, type ClientGroups } from "@nessa/client/internal"
import {
  latestSender,
  type WatchedClient,
} from "../workspace/adapters/gateway/latest-sender"
import type { BrowserPagesShown } from "../workspace/application/ports"
import type { VisitPage } from "./browser-everyday"
import { toldPages, type OpenTab, type ToldPages } from "./model/told-pages"

export interface BrowserPagesClient extends WatchedClient {
  readonly window: Pick<ClientGroups["window"], "publishBrowserPages">
}

const settleMs = 400
const titlesMs = 10_000

const places = (tabs: readonly OpenTab[]) =>
  JSON.stringify(tabs.map((tab) => [tab.key, tab.project, tab.url]))

export function pageTeller(options: {
  windowId: string
  connected: () => Promise<BrowserPagesClient>
  after: (ms: number, run: () => void) => () => void
  retryMs: number
  now: () => number
  history: () => Promise<VisitPage | null>
  onHistory: (changed: () => void) => void
}): BrowserPagesShown {
  let tabs: readonly OpenTab[] = []
  let told: string | undefined
  let known: VisitPage | null = null
  let due: { readonly ms: number; readonly cancel: () => void } | undefined
  let read = 0
  let revision = 0
  let listed = ""
  let titlesSince: number | undefined
  let wasRead = false
  let firstSeen = new Map<string, number>()
  const sender = latestSender<BrowserPagesClient, ToldPages>({
    connected: options.connected,
    after: options.after,
    retryMs: options.retryMs,
    async send(client, pages) {
      await client.window.publishBrowserPages({
        windowId: options.windowId,
        revision: ++revision,
        tabs: [...pages.tabs],
        visits: [...pages.visits],
        complete: pages.complete,
      })
    },
    refused(_pages, error) {
      console.warn("The gateway refused what the browser shows", error)
    },
  })
  const tell = async () => {
    due = undefined
    const turn = ++read
    let failed = false
    const history = await options.history().catch(() => {
      failed = true
      return known
    })
    if (turn !== read) return
    known = history
    if (failed) soon(options.retryMs)
    const rows = history?.rows ?? []
    const since =
      !wasRead && rows.length > 0 ? Math.min(...rows.map((row) => row.at)) : options.now()
    const seen = new Map(
      tabs.map((tab) => {
        const page = `${tab.key} ${tab.url}`
        return [page, firstSeen.get(page) ?? since] as const
      }),
    )
    if (wasRead || !failed) firstSeen = seen
    wasRead ||= !failed
    const pages = toldPages({
      windowId: options.windowId,
      tabs,
      visits: rows,
      more: history?.more ?? true,
      firstSeen: (tab) => seen.get(`${tab.key} ${tab.url}`) ?? since,
      limits: browserPageBounds,
    })
    const said = JSON.stringify(pages)
    if (said === told) {
      titlesSince = undefined
      return
    }
    const now = JSON.stringify([
      pages.tabs.map((page) => [page.projectId, page.pageId, page.address]),
      pages.visits.map((page) => page.address),
    ])
    if (told !== undefined && now === listed) {
      titlesSince ??= options.now()
      const left = titlesSince + titlesMs - options.now()
      if (left > 0) return soon(left)
    }
    titlesSince = undefined
    listed = now
    told = said
    sender.put(pages)
  }
  const soon = (ms: number) => {
    if (due && due.ms <= ms) return
    due?.cancel()
    due = { ms, cancel: options.after(ms, () => void tell()) }
  }
  options.onHistory(() => soon(settleMs))
  soon(settleMs)
  return {
    show(next) {
      if (next === tabs) return
      const moved = places(next) !== places(tabs)
      tabs = next
      if (!moved) titlesSince ??= options.now()
      soon(moved ? settleMs : titlesMs)
    },
  }
}
