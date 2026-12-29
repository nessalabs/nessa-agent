// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it } from "vitest"
import { ListScroll } from "./list-scroll"

it("[BOOKMARKPAGE-008|test|a-search-starts-at-the-top] goes to the top for a new search only", () => {
  const host = document.createElement("div")
  const root = createRoot(host)
  const show = (query: string, rows: string) =>
    act(() => root.render(<ListScroll query={query}>{rows}</ListScroll>))
  show("", "rows")
  const box = host.querySelector(".project-chats-scroll")
  if (!box) throw new Error("no list")
  box.scrollTop = 300
  show("", "other rows")
  expect(box.scrollTop).toBe(300)
  show("n", "rows")
  expect(box.scrollTop).toBe(0)
  act(() => root.unmount())
})
