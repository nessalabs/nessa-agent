// @vitest-environment jsdom
import { StrictMode, act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"
import { previewPane } from "../../host/window"
import { browserFavicons } from "./favicon-cache"
import { BrowserView } from "./browser-view"

vi.mock("../../host/window", () => ({ previewPane: vi.fn() }))

it("mounts outside the sidebar, parks its hidden webview, and restores the last observed address", async () => {
  vi.useFakeTimers()
  const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
  const previous = env.IS_REACT_ACT_ENVIRONMENT
  env.IS_REACT_ACT_ENVIRONMENT = true
  const host = document.createElement("main")
  document.body.append(host)
  const root = createRoot(host)
  const start = "http://localhost:3000/"
  const current = start + "report?q=1#chart"
  const initialIcon = "data:image/png;base64,cached"
  browserFavicons.remember(start, initialIcon)
  const changed = vi.fn()
  const invoke = vi.mocked(previewPane)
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
  try {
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
  } finally {
    await act(async () => root.unmount())
    host.remove()
    env.IS_REACT_ACT_ENVIRONMENT = previous
    vi.useRealTimers()
  }
})
