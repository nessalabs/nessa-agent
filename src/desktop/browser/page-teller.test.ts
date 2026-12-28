import { NessaRpcError, type ConnectionState } from "@nessa/client/internal"
import { describe, expect, it, vi } from "vitest"
import type { VisitPage } from "./browser-everyday"
import type { OpenTab } from "./model/told-pages"
import { pageTeller, type BrowserPagesClient } from "./page-teller"

type Sent = Parameters<BrowserPagesClient["window"]["publishBrowserPages"]>[0]

const tab = (url: string, title = ""): OpenTab => ({
  key: "ch_aaaaaaaaaa/web:1",
  project: "ch_aaaaaaaaaa",
  url,
  title,
})

function setup(
  history: () => Promise<VisitPage | null> = async () => null,
  open: () => Promise<void> = () => Promise.resolve(),
) {
  const sent: Sent[] = []
  const timers: { ms: number; run: () => void }[] = []
  let changed = () => {}
  let connection: (state: ConnectionState) => void = () => {}
  let now = 100
  let refuse: unknown
  const client: BrowserPagesClient = {
    window: {
      publishBrowserPages: async (pages) => {
        sent.push(pages)
        if (refuse) throw refuse
        return {}
      },
    },
    onConnectionStateChange(handler) {
      connection = handler
      return () => {}
    },
  }
  const teller = pageTeller({
    windowId: "w",
    connected: () => open().then(() => client),
    after(ms, run) {
      const timer = { ms, run }
      timers.push(timer)
      return () => {
        const at = timers.indexOf(timer)
        if (at >= 0) timers.splice(at, 1)
      }
    },
    retryMs: 9,
    now: () => now++,
    history,
    onHistory: (listener) => {
      changed = listener
    },
  })
  const settle = async () => {
    for (const { ms, run } of timers.splice(0)) {
      now += ms
      run()
    }
    await vi.waitFor(() => Promise.resolve())
    await new Promise((resolve) => setTimeout(resolve, 0))
  }
  return {
    teller,
    sent,
    settle,
    changed: () => changed(),
    connection: (state: ConnectionState) => connection(state),
    refuse: (error: unknown) => {
      refuse = error
    },
    timers,
  }
}

const addresses = (sent: Sent | undefined) => sent?.tabs.map((page) => page.address)

describe("telling the gateway what the browser shows", () => {
  it("[BROWSERPAGES-007|test|once-for-many-changes] sends many changes once, and nothing when nothing changed", async () => {
    const desk = setup()
    for (const url of ["https://a.com/", "https://b.com/", "https://c.com/"])
      desk.teller.show([tab(url)])
    await desk.settle()
    expect(desk.sent.map(addresses)).toEqual([["https://c.com/"]])
    desk.changed()
    desk.teller.show([tab("https://c.com/")])
    await desk.settle()
    expect(desk.sent).toHaveLength(1)
  })

  it("[BROWSERPAGES-007|test|history-changed] sends the history when it changes", async () => {
    let rows: VisitPage["rows"] = []
    const desk = setup(async () => ({ rows, more: false }))
    await desk.settle()
    rows = [{ id: "1", url: "https://a.com/", title: "A", at: 5 }]
    desk.changed()
    await desk.settle()
    expect(desk.sent.at(-1)?.visits.map((page) => page.address)).toEqual([
      "https://a.com/",
    ])
    rows = []
    desk.changed()
    await desk.settle()
    expect(desk.sent.at(-1)?.visits).toEqual([])
  })

  it("[BROWSERPAGES-007|test|connected-again] says it again to a new connection and after a failure, but not after a refusal", async () => {
    const desk = setup()
    desk.teller.show([tab("https://a.com/")])
    desk.refuse(new Error("gone"))
    await desk.settle()
    expect(desk.sent).toHaveLength(1)
    desk.refuse(undefined)
    await desk.settle()
    expect(desk.sent).toHaveLength(2)
    desk.connection({ status: "connected" } as ConnectionState)
    await desk.settle()
    expect(desk.sent.map(addresses)).toEqual(Array(3).fill(["https://a.com/"]))
    const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
    desk.refuse(new NessaRpcError("not_allowed", "no"))
    desk.teller.show([tab("https://b.com/")])
    await desk.settle()
    expect(desk.sent).toHaveLength(4)
    expect(desk.timers).toEqual([])
    warned.mockRestore()
  })

  it("[BROWSERPAGES-007|test|once-after-a-failure] tells a connection that came back once, not again when the retry was due", async () => {
    const desk = setup()
    desk.refuse(new Error("gone"))
    desk.teller.show([tab("https://a.com/")])
    await desk.settle()
    desk.refuse(undefined)
    desk.connection({ status: "connected" } as ConnectionState)
    await desk.settle()
    await desk.settle()
    expect(desk.sent).toHaveLength(2)
  })

  it("[BROWSERPAGES-007|test|while-connecting] sends once what came while it was still connecting", async () => {
    let connect = () => {}
    const opened = new Promise<void>((resolve) => (connect = resolve))
    const desk = setup(undefined, () => opened)
    desk.teller.show([tab("https://a.com/")])
    await desk.settle()
    desk.teller.show([tab("https://b.com/")])
    await desk.settle()
    connect()
    await desk.settle()
    expect(desk.sent.map(addresses)).toEqual([["https://b.com/"]])
  })

  it("[BROWSERPAGES-007|test|no-connection] waits before it tries again, also when a page came while it tried", async () => {
    let tries = 0
    let fail = () => {}
    const desk = setup(undefined, () => {
      tries += 1
      if (tries > 3) return new Promise(() => {})
      if (tries > 1) return Promise.reject(new Error("offline"))
      return new Promise((_, reject) => (fail = () => reject(new Error("offline"))))
    })
    desk.teller.show([tab("https://a.com/")])
    await desk.settle()
    desk.teller.show([tab("https://b.com/")])
    await desk.settle()
    fail()
    await desk.settle()
    expect(tries).toBe(1)
    expect(desk.timers.map(({ ms }) => ms)).toEqual([9])
  })

  it("[BROWSERPAGES-007|test|only-titles] waits longer while only titles change, and not for a new page", async () => {
    const desk = setup()
    desk.teller.show([tab("https://a.com/", "1")])
    await desk.settle()
    desk.teller.show([tab("https://a.com/", "2")])
    expect(desk.timers.map(({ ms }) => ms)).toEqual([10_000])
    desk.teller.show([tab("https://b.com/", "3")])
    expect(desk.timers.map(({ ms }) => ms)).toEqual([400])
  })

  it("[BROWSERPAGES-007|test|moved-between-projects] says at once that a tab went to another project", async () => {
    const desk = setup()
    const page = tab("https://a.com/", "A")
    desk.teller.show([page])
    await desk.settle()
    desk.teller.show([{ ...page, project: "ch_bbbbbbbbbb" }])
    await desk.settle()
    expect(desk.sent.at(-1)?.tabs[0]?.projectId).toBe("ch_bbbbbbbbbb")
  })

  it("[BROWSERPAGES-007|test|cleared-after-a-title] says a cleared history at once, though only a title changed before", async () => {
    let rows: VisitPage["rows"] = [{ id: "1", url: "https://a.com/", title: "", at: 5 }]
    const desk = setup(async () => ({ rows, more: false }))
    await desk.settle()
    const titled = (title: string) => {
      rows = rows.map((row) => ({ ...row, title }))
      desk.changed()
      expect(desk.timers.map(({ ms }) => ms)).toEqual([400])
    }
    titled("A")
    await desk.settle()
    expect(desk.sent).toHaveLength(1)
    await desk.settle()
    expect(desk.sent.at(-1)?.visits[0]?.title).toBe("A")
    titled("B")
    await desk.settle()
    rows = []
    desk.changed()
    await desk.settle()
    expect(desk.sent.at(-1)?.visits).toEqual([])
  })

  it("[BROWSERPAGES-007|test|history-unread] keeps the history it had when a read fails, and reads again", async () => {
    const visit = { id: "1", url: "https://a.com/", title: "A", at: 5 }
    let read = async (): Promise<VisitPage | null> => ({ rows: [visit], more: false })
    const desk = setup(() => read())
    await desk.settle()
    read = () => Promise.reject(new Error("busy"))
    desk.teller.show([tab("https://b.com/")])
    await desk.settle()
    expect(desk.sent.at(-1)?.visits).toHaveLength(1)
    read = async () => ({ rows: [], more: false })
    await desk.settle()
    expect(desk.sent.at(-1)?.visits).toEqual([])
  })

  it("[BROWSERPAGES-006|test|restored-tab] gives a tab from before the known history a time no later than it", async () => {
    const visit = { id: "1", url: "https://a.com/", title: "A", at: 5 }
    const desk = setup(async () => ({ rows: [visit], more: true }))
    desk.teller.show([tab("https://old.com/")])
    await desk.settle()
    expect(desk.sent.at(-1)?.tabs[0]?.visitedAtMs).toBe(5)
    desk.teller.show([tab("https://new.com/")])
    await desk.settle()
    expect(desk.sent.at(-1)?.tabs[0]?.visitedAtMs).toBeGreaterThan(99)
  })

  it("[BROWSERPAGES-006|test|restored-tab] does so when the history is first read on a later try", async () => {
    const visit = { id: "1", url: "https://a.com/", title: "A", at: 5 }
    let read = (): Promise<VisitPage | null> => Promise.reject(new Error("busy"))
    const desk = setup(() => read())
    desk.teller.show([tab("https://old.com/")])
    await desk.settle()
    read = async () => ({ rows: [visit], more: true })
    await desk.settle()
    expect(desk.sent.at(-1)?.tabs[0]?.visitedAtMs).toBe(5)
  })
})
