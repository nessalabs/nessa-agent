// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  listenBrowserPopup,
  popupNotice,
  previewPane,
  type BrowserPopup,
} from "../../host/window"
import { ClockProvider } from "../../clock"
import { BrowserView } from "./browser-view"
import { offerPage, releasePage } from "./live-pages"

vi.mock("../../host/window", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../host/window")>()),
  previewPane: vi.fn(async () => null),
  listenBrowserPopup: vi.fn(async () => () => {}),
  listenBrowserBlocked: vi.fn(async () => () => {}),
  listenBrowserPasskey: vi.fn(async () => () => {}),
}))

const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
const clock = () => 0
const invoke = vi.mocked(previewPane)
let host: HTMLElement
let root: ReturnType<typeof createRoot>
let announce: (popup: BrowserPopup) => void

beforeEach(async () => {
  env.IS_REACT_ACT_ENVIRONMENT = true
  vi.useFakeTimers()
  invoke.mockReset()
  invoke.mockResolvedValue(null)
  vi.mocked(listenBrowserPopup).mockImplementation(async (handler) => {
    announce = handler
    return () => undefined
  })
  host = document.body.appendChild(document.createElement("main"))
  root = createRoot(host)
  offerPage("tab", "pop-up")
  releasePage("pop-up", {
    key: "live",
    url: "https://shop.test/",
    title: "Shop",
    favicon: null,
    audible: false,
    permission: null,
    popups: [],
  })
  await act(async () =>
    root.render(
      <ClockProvider now={clock} elapsed={clock}>
        <BrowserView takes="tab" initialUrl="https://shop.test/" />
      </ClockProvider>,
    ),
  )
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  vi.useRealTimers()
})

const open = (...ids: number[]) =>
  act(async () => announce({ key: "live", open: ids.map((id) => ({ id, size: null })) }))
const framed = () =>
  [...host.querySelectorAll<HTMLElement>("[data-popup-window]")].map(
    (each) => each.dataset.popupWindow,
  )
const pressClose = () =>
  act(async () =>
    host.querySelector<HTMLElement>('button[aria-label="Close window"]')?.click(),
  )
const closed = () =>
  invoke.mock.calls.flatMap(([, action]) =>
    action.kind === "popup" && action.act.kind === "close" ? [action.id] : [],
  )

it("[POPWIN-002|component|closes-while-stuck] closes a window whose page answers nothing", async () => {
  invoke.mockImplementation((_, action) =>
    action.kind === "popup" && action.act.kind !== "close"
      ? new Promise(() => {})
      : Promise.resolve(null),
  )
  await open(3)
  expect(framed()).toEqual(["3"])
  expect(host.textContent).toContain("Loading…")
  await pressClose()
  expect(closed()).toEqual([3])
  await open()
  expect(framed()).toEqual([])
})

it("[POPWIN-003|component|newest-first] frames the newest window and goes back to the one under it", async () => {
  await open(3)
  await open(3, 5)
  expect(framed()).toEqual(["5"])
  await pressClose()
  expect(closed()).toEqual([5])
  await open(3)
  expect(framed()).toEqual(["3"])
  expect(closed()).toEqual([5])
})

it("[POPWIN-003|component|own-page-only] ignores the windows of another page", async () => {
  await act(async () => announce({ key: "other", open: [{ id: 1, size: null }] }))
  expect(framed()).toEqual([])
})

it("reads the host's list whole or not at all", () => {
  expect(
    popupNotice({
      key: "live",
      open: [
        { id: 1, size: [500, 600] },
        { id: 2, size: null },
      ],
    }),
  ).toEqual({
    key: "live",
    open: [
      { id: 1, size: { width: 500, height: 600 } },
      { id: 2, size: null },
    ],
  })
  for (const wrong of [
    null,
    { key: "live", open: true },
    { open: [] },
    { key: "live", open: [{ size: null }] },
  ])
    expect(popupNotice(wrong)).toBeNull()
})
