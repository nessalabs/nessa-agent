// @vitest-environment jsdom
import { StrictMode, act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { previewPane } from "../../host/window"
import { browserFavicons } from "./favicon-cache"
import { BrowserView } from "./browser-view"

vi.mock("../../host/window", () => ({ previewPane: vi.fn() }))

const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
const invoke = vi.mocked(previewPane)
let previous: boolean | undefined
let host: HTMLElement
let root: ReturnType<typeof createRoot>

beforeEach(() => {
  previous = env.IS_REACT_ACT_ENVIRONMENT
  env.IS_REACT_ACT_ENVIRONMENT = true
  vi.useFakeTimers()
  invoke.mockReset()
  host = document.createElement("main")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  env.IS_REACT_ACT_ENVIRONMENT = previous
  vi.useRealTimers()
})

it("mounts outside the sidebar, parks its hidden webview, and restores the last observed address", async () => {
  const start = "http://localhost:3000/"
  const current = start + "report?q=1#chart"
  const initialIcon = "data:image/png;base64,cached"
  browserFavicons.remember(start, initialIcon)
  const changed = vi.fn()
  invoke.mockImplementation(async (_, action) =>
    action.kind === "read"
      ? {
          url: current,
          favicon: null,
          faviconSettled: true,
          canGoBack: false,
          canGoForward: false,
        }
      : null,
  )
  const render = (active: boolean) =>
    act(async () => {
      root.render(
        <StrictMode>
          <BrowserView initialUrl={start} active={active} onLocationChange={changed} />
        </StrictMode>,
      )
    })
  await render(true)
  expect(invoke.mock.calls.filter(([, a]) => a.kind === "show")).toHaveLength(1)
  expect(changed).toHaveBeenCalledWith({ url: start, favicon: initialIcon })
  expect(changed).toHaveBeenCalledWith({ url: current, favicon: null })
  await render(false)
  invoke.mockClear()
  await act(async () => vi.advanceTimersByTimeAsync(299999))
  expect(invoke).not.toHaveBeenCalled()
  await act(async () => vi.advanceTimersByTimeAsync(1))
  expect(invoke.mock.calls.map(([, a]) => a.kind)).toEqual(["close"])
  await render(true)
  expect(invoke).toHaveBeenCalledWith(
    expect.any(String),
    expect.objectContaining({ kind: "show", url: current }),
  )
  expect(host.querySelector("input")?.value).toBe(current)
})

it("keeps the ten live views when the host rejects creating the eleventh", async () => {
  const urls = Array.from({ length: 11 }, (_, i) => `http://localhost:3000/${i}`)
  invoke.mockImplementation(async (_, action) => {
    if (action.kind === "show" && action.url === urls[10])
      throw Error("Native view unavailable")
    return null
  })
  const render = (count: number, firstVisible: boolean) =>
    act(async () => {
      root.render(
        urls
          .slice(0, count)
          .map((url, i) => (
            <BrowserView key={url} initialUrl={url} active={i !== 0 || firstVisible} />
          )),
      )
    })
  await render(10, true)
  expect(invoke.mock.calls.filter(([, a]) => a.kind === "show")).toHaveLength(10)
  await render(10, false)
  invoke.mockClear()
  await render(11, false)
  expect(host.querySelector('[role="alert"]')?.textContent).toBe(
    "Native view unavailable",
  )
  expect(invoke.mock.calls.filter(([, a]) => a.kind === "close")).toHaveLength(0)
})

it("does not apply a previous visit's native read after submitting another address", async () => {
  const start = "http://localhost:3000/first"
  const next = "http://localhost:3000/second"
  let resolveRead: ((page: Awaited<ReturnType<typeof previewPane>>) => void) | undefined
  invoke.mockImplementation(async (_, action) =>
    action.kind === "read"
      ? new Promise((resolve) => {
          resolveRead = resolve
        })
      : null,
  )
  const changed = vi.fn()
  await act(async () =>
    root.render(<BrowserView initialUrl={start} onLocationChange={changed} />),
  )
  expect(resolveRead).toBeDefined()
  const field = host.querySelector("input")
  if (!field) throw Error("Browser address field is missing")
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      next,
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () =>
    host
      .querySelector("form")
      ?.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })),
  )
  await act(async () =>
    resolveRead?.({
      url: start,
      favicon: null,
      faviconSettled: true,
      canGoBack: false,
      canGoForward: false,
    }),
  )
  expect(changed).toHaveBeenLastCalledWith({ url: next, favicon: null })
})

it.each([
  ["app.local:3000", "https://app.local:3000/"],
  ["example.com:8080/a?q=1#b", "https://example.com:8080/a?q=1#b"],
  ["localhost:3000", "http://localhost:3000/"],
  ["http://app.local:3000", "http://app.local:3000/"],
])("opens the address %s", async (input, expected) => {
  invoke.mockResolvedValue(null)
  await act(async () => root.render(<BrowserView initialUrl={input} />))
  expect(invoke).toHaveBeenCalledWith(
    expect.any(String),
    expect.objectContaining({ kind: "show", url: expected }),
  )
})

it.each(["file:///etc/hosts", "javascript:123", "example.com:65536"])(
  "refuses the invalid web address %s",
  async (input) => {
    invoke.mockResolvedValue(null)
    await act(async () => root.render(<BrowserView initialUrl={input} />))
    expect(host.querySelector('[role="alert"]')?.textContent).toBeTruthy()
    expect(invoke.mock.calls.some(([, action]) => action.kind === "show")).toBe(false)
  },
)
