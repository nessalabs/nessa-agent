import { describe, expect, it } from "vitest"
import { browserPageBounds } from "@nessa/client/internal"
import { toldPages, type OpenTab, type VisitedPage } from "./told-pages"

const project = "ch_aaaaaaaaaa"
const tab = (url: string, title = "", key = `${project}/web:1`): OpenTab => ({
  key,
  project,
  url,
  title,
})
const visit = (id: number, url: string, title = ""): VisitedPage => ({
  id: String(id),
  url,
  title,
  at: id,
})
const told = (tabs: OpenTab[], visits: VisitedPage[], more = false) =>
  toldPages({
    windowId: "w",
    tabs,
    visits,
    more,
    firstSeen: () => 7,
    limits: browserPageBounds,
  })
const size = (value: unknown) => new TextEncoder().encode(JSON.stringify(value)).length

describe("what the browser tells the gateway", () => {
  it("[BROWSERPAGES-006|test|latest-visit] gives an address once, with its latest visit, and a tab the time of its page", () => {
    const pages = told(
      [tab("https://a.com/", "A"), tab("https://new.com/", "", `${project}/web:2`)],
      [
        visit(3, "https://b.com/"),
        visit(9, "https://a.com/"),
        visit(5, "https://b.com/"),
      ],
    )
    expect(pages.tabs.map((page) => page.visitedAtMs)).toEqual([9, 7])
    expect(pages.visits.map((page) => [page.address, page.visitedAtMs])).toEqual([
      ["https://a.com/", 9],
      ["https://b.com/", 5],
    ])
    expect(pages.complete).toBe(true)
  })

  it("[BROWSERPAGES-006|test|only-pages] tells web pages only, and none that carries a password", () => {
    const addresses = [
      "about:blank",
      "file:///etc/passwd",
      "https://ada:secret@a.com/",
      `https://a.com/${"a".repeat(2048)}`,
    ]
    const pages = told(
      addresses.map((url) => tab(url)),
      addresses.map((url, at) => visit(at, url)),
    )
    expect(pages.tabs).toEqual([])
    expect(pages.visits).toEqual([])
    const elsewhere = { ...tab("https://a.com/"), project: "gateway-conversations" }
    expect(told([elsewhere], []).tabs).toEqual([])
    expect(pages.complete).toBe(false)
    expect(told([tab("about:blank")], []).complete).toBe(true)
  })

  it("[BROWSERPAGES-006|test|fits-one-message] keeps to what one message holds, tabs before visits, and says when it cut", () => {
    const long = (at: number) => `https://a.com/${at}/${"é".repeat(600)}`
    const tabs = [tab(long(1), "é".repeat(400))]
    const many = Array.from({ length: 300 }, (_, at) => visit(at, long(at)))
    const pages = told(tabs, many)
    expect(size(pages)).toBeLessThan(60 * 1024)
    expect(pages.tabs).toHaveLength(1)
    expect([...(pages.tabs[0]?.title ?? "")]).toHaveLength(256)
    expect(pages.visits[0]?.visitedAtMs).toBe(299)
    expect(pages.complete).toBe(false)
    const short = Array.from({ length: 300 }, (_, at) => visit(at, `https://a.com/${at}`))
    expect(told([], short).visits).toHaveLength(browserPageBounds.pages)
    const everyTab = short.map((page) => tab(page.url, "", page.id))
    expect(told(everyTab, short).tabs[0]?.visitedAtMs).toBe(299)
    expect(told([], [], true).complete).toBe(false)
  })
})
