// @vitest-environment jsdom
import { StrictMode, act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { previewPane } from "../../host/window"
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
const asked = (key: string) =>
  invoke.mock.calls.filter(([to]) => to === key).map(([, { kind }]) => kind)
let host: HTMLElement
let root: ReturnType<typeof createRoot>

beforeEach(() => {
  env.IS_REACT_ACT_ENVIRONMENT = true
  vi.useFakeTimers()
  invoke.mockClear()
  host = document.body.appendChild(document.createElement("main"))
  root = createRoot(host)
})

afterEach(() => {
  host.remove()
  vi.useRealTimers()
})

it("[LINKPOP-004|component|taken-once] keeps one live page, with its sign-in sheet, through a repeated mount and closes it at the end", async () => {
  offerPage("tab", "pop-up")
  releasePage("pop-up", {
    key: "live",
    url: "https://one.test/",
    title: "One",
    favicon: null,
    audible: false,
    permission: null,
    popups: [{ id: 4, size: null }],
  })
  await act(async () =>
    root.render(
      <StrictMode>
        <ClockProvider now={clock} elapsed={clock}>
          <BrowserView takes="tab" initialUrl="https://one.test/" />
        </ClockProvider>
      </StrictMode>,
    ),
  )
  expect(asked("live")).not.toContain("close")
  expect(invoke.mock.calls.map(([, { kind }]) => kind)).not.toContain("show")
  expect(host.textContent + host.innerHTML).toContain("Close window")
  await act(async () => root.unmount())
  expect(asked("live").filter((kind) => kind === "close")).toHaveLength(1)
})
