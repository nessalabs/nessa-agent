// @vitest-environment jsdom
import { act, createElement } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import type { KeptPage } from "../../conversation"
import { useKeptPageTab } from "./use-kept-page-tab"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const page = (artifactId: string): KeptPage => ({
  artifactId,
  version: 1,
  title: artifactId,
  digest: artifactId,
  size: 1,
})
const both = [page("a"), page("b")]

let root: Root
let tab: ReturnType<typeof useKeptPageTab>
function Probe({ pages, over }: { pages: readonly KeptPage[]; over: string }) {
  tab = useKeptPageTab(pages, over)
  return null
}
const draw = (pages: readonly KeptPage[], over = "chat") =>
  act(() => root.render(createElement(Probe, { pages, over })))

beforeEach(() => {
  root = createRoot(document.createElement("div"))
  draw(both)
  act(() => tab.show("a"))
})
afterEach(() => act(() => root.unmount()))

it("shows the page whose dot was chosen, and leaves it (CHATVIEW-028)", () => {
  expect(tab.page?.artifactId).toBe("a")
  act(() => tab.show("b"))
  expect(tab.page?.artifactId).toBe("b")
  act(() => tab.leave())
  expect(tab.page).toBeUndefined()
})

it("leaves a page that lost its dot, and does not bring it back with the dot (CHATVIEW-026)", () => {
  draw([page("b")])
  expect(tab.page).toBeUndefined()
  draw(both)
  expect(tab.page).toBeUndefined()
})

it("leaves the page when another chat opens (CHATVIEW-028)", () => {
  draw(both, "other")
  expect(tab.page).toBeUndefined()
  draw(both, "chat")
  expect(tab.page).toBeUndefined()
})
