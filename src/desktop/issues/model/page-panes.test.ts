import { expect, it } from "vitest"
import {
  paneCount,
  panesOf,
  singlePane,
  splitPane,
  type PaneLayout,
} from "../../split-panes/model/pane-layout"
import { pageItem, paneItemKey, sessionItem } from "../../workspace/model/pane-item"
import {
  fullIndex,
  heldPages,
  layoutAt,
  onePlaceEach,
  pagesOf,
  stripTabs,
  tabIdOf,
  withoutPages,
  type PaneHomes,
} from "./page-panes"
import type { ProjectTab } from "./project-tabs"

const page = (id: string) => paneItemKey(pageItem(id))
const chat = (id: string) => paneItemKey(sessionItem(id))

function side(...items: string[]): PaneLayout {
  const [first = "", ...rest] = items
  return rest.reduce(
    (layout, item) => splitPane(layout, layout.focused, "right", item)!,
    singlePane(first),
  )
}

const web = (id: string): ProjectTab => ({ kind: "browser", id, url: "", title: null })

const choices: readonly (PaneLayout | null)[] = [
  null,
  singlePane(chat("a")),
  singlePane(page("web:1")),
  side(chat("a"), page("web:1")),
  side(page("web:2"), page("web:1")),
  side(chat("a"), page("web:3")),
]

const keys = ["p/lead", "p/web:1", "p/web:2"]

function* everyHomes(): Generator<PaneHomes> {
  for (const front of [null, ...keys])
    for (const panes of choices)
      for (const first of choices)
        for (const second of choices)
          for (const third of choices)
            yield {
              front,
              panes,
              layouts: { [keys[0]!]: first, [keys[1]!]: second, [keys[2]!]: third },
            }
}

it("[TABSPLIT-001|unit|every-arrangement] leaves each open page in one tab's panes and no closed page in any", () => {
  const open = new Set(["web:1", "web:2"])
  let seen = 0
  for (const homes of everyHomes()) {
    seen += 1
    const after = onePlaceEach(homes, open)
    const drawn = keys.map((key) => pagesOf(layoutAt(after, key)))
    const all = drawn.flat()
    expect(new Set(all).size).toBe(all.length)
    expect(all.every((each) => open.has(each))).toBe(true)
    if (homes.front === null) expect(pagesOf(after.panes)).toEqual([])
    else
      for (const each of pagesOf(homes.panes).filter((id) => open.has(id)))
        expect(pagesOf(after.panes)).toContain(each)
    const before = new Set(keys.flatMap((key) => pagesOf(layoutAt(homes, key))))
    for (const each of before) if (open.has(each)) expect(all).toContain(each)
    for (const [held, key] of heldPages(after)) expect(tabIdOf(key)).not.toBe(held)
    expect(onePlaceEach(after, open)).toBe(after)
  }
  expect(seen).toBeGreaterThan(5_000)
})

it("[TABSPLIT-001|unit|chats-stay] takes out only pages and leaves every chat's pane", () => {
  const layout = side(chat("a"), page("web:1"), chat("b"))
  const kept = withoutPages(layout, () => true)!
  expect(paneCount(kept)).toBe(2)
  expect(panesOf(kept).map((pane) => pane.item)).toEqual([chat("a"), chat("b")])
  expect(withoutPages(singlePane(page("web:1")), () => true)).toBeNull()
  expect(withoutPages(layout, () => false)).toBe(layout)
})

it("[TABSPLIT-001|unit|strip] hides a held page from the strip and keeps the order a drag asks for", () => {
  const tabs = ["web:1", "web:2", "web:3", "web:4"].map(web)
  const held = new Map([["web:2", "p/web:3"]])
  expect(stripTabs(tabs, held).map((tab) => tab.id)).toEqual(["web:1", "web:3", "web:4"])
  expect(stripTabs(tabs, new Map())).toBe(tabs)
  expect(fullIndex(tabs, held, "web:4", 1)).toBe(2)
  expect(fullIndex(tabs, held, "web:1", 0)).toBe(1)
  expect(fullIndex(tabs, held, "web:1", 2)).toBe(3)
})
