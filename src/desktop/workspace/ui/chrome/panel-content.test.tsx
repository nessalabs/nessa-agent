// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { expect, it, vi } from "vitest"
import { loadWorkspace, openBrowserTab, openSession } from "../../adapters/store/commands"
import { testStore } from "../../testing"
import { coverRegion } from "../../../ui/cover"
import { PanelContent } from "./panel-content"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const { bookmark } = vi.hoisted(() => ({ bookmark: vi.fn() }))

vi.mock("./cloud-browser-source", () => ({
  useCloudBrowserSource: (owner: string) => owner,
}))
vi.mock("../../../browser/browser-view", () => ({
  BrowserView: ({
    forwardSource,
    active,
    controlRef,
  }: {
    forwardSource: string
    active: boolean
    controlRef?: { current: unknown }
  }) => {
    if (controlRef) controlRef.current = { bookmark }
    return <div data-owner={forwardSource} data-active={active} />
  },
}))

it("keeps each retained browser on its owning chat when focus changes", async () => {
  const store = testStore()
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  store.dispatch(openBrowserTab("a"))
  store.dispatch(openSession({ sessionId: "b" }))
  store.dispatch(openBrowserTab("b"))
  const host = document.createElement("div")
  const root = createRoot(host)
  try {
    await act(async () =>
      root.render(
        <Provider store={store}>
          <PanelContent open />
        </Provider>,
      ),
    )
    const browserA = host.querySelector('[data-owner="a"]')
    const browserB = host.querySelector('[data-owner="b"]')
    expect(browserA?.getAttribute("data-active")).toBe("false")
    expect(browserB?.getAttribute("data-active")).toBe("true")
    await act(async () => {
      store.dispatch(openSession({ sessionId: "a" }))
    })
    expect(browserA?.getAttribute("data-active")).toBe("true")
    expect(browserB?.getAttribute("data-active")).toBe("false")
    expect(host.querySelector('[data-owner="a"]')).toBe(browserA)
    expect(host.querySelector('[data-owner="b"]')).toBe(browserB)
  } finally {
    await act(async () => root.unmount())
  }
})

it("[BROWSERMARK-004] bookmarks the panel's page by key, but not while the panel is covered", async () => {
  const store = testStore()
  await store.dispatch(loadWorkspace())
  store.dispatch(openSession({ sessionId: "a" }))
  store.dispatch(openBrowserTab("a"))
  const page = document.body.appendChild(document.createElement("div"))
  const host = page.appendChild(document.createElement("div"))
  const root = createRoot(host)
  const press = () =>
    act(async () => {
      window.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "B",
          code: "KeyB",
          ctrlKey: true,
          shiftKey: true,
          cancelable: true,
        }),
      )
    })
  try {
    await act(async () =>
      root.render(
        <Provider store={store}>
          <PanelContent open />
        </Provider>,
      ),
    )
    await press()
    expect(bookmark).toHaveBeenCalledTimes(1)
    const covering = coverRegion(host)
    await press()
    expect(bookmark).toHaveBeenCalledTimes(1)
    covering.release()
    page.setAttribute("data-page", "")
    await press()
    expect(bookmark).toHaveBeenCalledTimes(1)
    page.removeAttribute("data-page")
    await press()
    expect(bookmark).toHaveBeenCalledTimes(2)
  } finally {
    await act(async () => root.unmount())
    page.remove()
  }
})
