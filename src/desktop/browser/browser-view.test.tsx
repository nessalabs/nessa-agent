import type { ReactNode } from "react"
// @vitest-environment jsdom
import { StrictMode, act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { listenBrowserBlocked, previewPane, type BrowserBlocked } from "../../host/window"
import { browserFavicons } from "./favicon-cache"
import { BrowserView, type BrowserControls } from "./browser-view"
import type { BrowserForwardSource } from "./browser-forwards"
import { answerOutsideApp } from "./browser-everyday"
import { BrowserRuntimeProvider, createBrowserRuntime } from "./browser-runtime"
import { ClockProvider } from "../../clock"

const ticks = 0
const clockNow = () => ticks
function show(node: ReactNode) {
  root.render(
    <ClockProvider now={clockNow} elapsed={clockNow}>
      {node}
    </ClockProvider>,
  )
}

vi.mock("../../host/window", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../host/window")>()),
  previewPane: vi.fn(),
  listenBrowserBlocked: vi.fn(async () => () => {}),
  listenBrowserPasskey: vi.fn(async () => () => {}),
  listenBrowserPopup: vi.fn(async () => () => {}),
}))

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

const makeRoom = async (during = async () => {}) => {
  const keys: string[] = []
  const each = invoke.getMockImplementation()
  invoke.mockImplementation(async (key, action) => {
    if (!keys.includes(key)) keys.push(key)
    const answer = await each?.(key, action)
    return action.kind === "read" && answer && typeof answer === "object"
      ? { ...answer, memory: { process: keys.indexOf(key), used: 2, room: 1 } }
      : (answer ?? null)
  })
  const later = document.createElement("div")
  const other = createRoot(later)
  const see = (active: boolean) =>
    act(async () =>
      other.render(
        <ClockProvider now={clockNow} elapsed={clockNow}>
          <BrowserView initialUrl="http://localhost:3000/later" active={active} />
        </ClockProvider>,
      ),
    )
  await see(true)
  await see(false)
  await act(async () => vi.advanceTimersByTimeAsync(5_000))
  await during()
  await act(async () => other.unmount())
  if (each) invoke.mockImplementation(each)
}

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
          title: null,
          audible: false,
          snapshot: null,
          canGoBack: false,
          canGoForward: false,
        }
      : null,
  )
  const render = (active: boolean) =>
    act(async () => {
      show(
        <StrictMode>
          <BrowserView initialUrl={start} active={active} onLocationChange={changed} />
        </StrictMode>,
      )
    })
  await render(true)
  expect(invoke.mock.calls.filter(([, a]) => a.kind === "show")).toHaveLength(1)
  expect(changed).toHaveBeenCalledWith({
    url: start,
    favicon: initialIcon,
    title: null,
    audible: false,
  })
  expect(changed).toHaveBeenCalledWith({
    url: current,
    favicon: null,
    title: null,
    audible: false,
  })
  await render(false)
  invoke.mockClear()
  await act(async () => vi.advanceTimersByTimeAsync(6 * 60 * 60_000))
  expect(new Set(invoke.mock.calls.map(([, a]) => a.kind))).toEqual(new Set(["read"]))
  const before = invoke.mock.calls[0]?.[0]
  await makeRoom()
  expect(
    invoke.mock.calls
      .filter(([id]) => id === before)
      .map(([, a]) => a.kind)
      .at(-1),
  ).toBe("close")
  invoke.mockClear()
  await act(async () => vi.advanceTimersByTimeAsync(5000))
  expect(invoke).not.toHaveBeenCalled()
  await render(true)
  expect(invoke).toHaveBeenCalledWith(
    expect.any(String),
    expect.objectContaining({ kind: "show", url: current }),
  )
  expect(addressOf(host)).toBe(current)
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
      show(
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
  expect(host.querySelector('[role="alert"]')?.getAttribute("data-failure-details")).toBe(
    "Native view unavailable",
  )
  const failedKey = invoke.mock.calls.find(([, a]) => a.kind === "show")?.[0]
  expect(invoke.mock.calls.filter(([, a]) => a.kind === "close")).toEqual([
    [failedKey, { kind: "close" }],
  ])
})

it.each([false, true])(
  "ignores a previous visit's settled read after a new address (rejected=%s)",
  async (rejectStaleRead) => {
    const start = "http://localhost:3000/first"
    const next = "http://localhost:3000/second"
    let rejectRead: ((error: Error) => void) | undefined
    let resolveRead: ((page: Awaited<ReturnType<typeof previewPane>>) => void) | undefined
    invoke.mockImplementation(async (_, action) =>
      action.kind === "read"
        ? new Promise((resolve, reject) => {
            resolveRead = resolve
            rejectRead = reject
          })
        : null,
    )
    const changed = vi.fn()
    await act(async () =>
      show(<BrowserView initialUrl={start} onLocationChange={changed} />),
    )
    expect(resolveRead).toBeDefined()
    await act(async () =>
      host.querySelector<HTMLButtonElement>("button.browser-address")?.click(),
    )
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
      field.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
      ),
    )
    await act(async () =>
      rejectStaleRead
        ? rejectRead?.(Error("Old page failed"))
        : resolveRead?.({
            url: start,
            favicon: null,
            faviconSettled: true,
            title: null,
            audible: false,
            snapshot: null,
            canGoBack: false,
            canGoForward: false,
          }),
    )
    expect(host.querySelector('[role="alert"]')).toBeNull()
    expect(changed).toHaveBeenLastCalledWith({
      url: next,
      favicon: null,
      title: null,
      audible: false,
    })
  },
)

it.each([
  ["app.local:3000", "https://app.local:3000/"],
  ["example.com:8080/a?q=1#b", "https://example.com:8080/a?q=1#b"],
  ["localhost:3000", "http://localhost:3000/"],
  ["http://app.local:3000", "http://app.local:3000/"],
  ["browser tests", "https://www.google.com/search?q=browser%20tests"],
  ["nessa", "https://www.google.com/search?q=nessa"],
])("opens the address %s", async (input, expected) => {
  invoke.mockResolvedValue(null)
  await act(async () => show(<BrowserView initialUrl={input} />))
  expect(invoke).toHaveBeenCalledWith(
    expect.any(String),
    expect.objectContaining({ kind: "show", url: expected }),
  )
})

it.each(["file:///etc/hosts", "javascript:123", "example.com:65536"])(
  "refuses the invalid web address %s",
  async (input) => {
    invoke.mockResolvedValue(null)
    await act(async () => show(<BrowserView initialUrl={input} />))
    expect(host.querySelector('[role="alert"]')?.textContent).toBeTruthy()
    expect(invoke.mock.calls.some(([, action]) => action.kind === "show")).toBe(false)
  },
)

it("releases the failed view, keeps its sibling usable, and retries the same address with a fresh view", async () => {
  const url = "https://gii/"
  const sibling = vi.fn()
  let rejectRead = true
  invoke.mockImplementation(async (_, action) => {
    if (action.kind === "read" && rejectRead) throw Error("Browser process exited")
    return null
  })
  const render = (active: boolean) =>
    act(async () => {
      show(
        <>
          <button onClick={sibling}>Chat</button>
          <BrowserView active={active} initialUrl={url} />
        </>,
      )
    })
  await render(true)
  const first = invoke.mock.calls.find(([, a]) => a.kind === "show")?.[0]
  expect(invoke).toHaveBeenCalledWith(first, { kind: "close" })
  expect(host.querySelector('[role="alert"]')?.textContent).toContain(
    "This page didn’t load",
  )
  host.querySelector("button")?.click()
  expect(sibling).toHaveBeenCalledOnce()
  await render(false)
  expect(host.querySelector("section")?.hidden).toBe(true)
  await act(async () => vi.advanceTimersByTimeAsync(600_000))
  expect(invoke.mock.calls.filter(([, a]) => a.kind === "read")).toHaveLength(1)
  await render(true)
  rejectRead = false
  await act(async () => host.querySelector<HTMLButtonElement>("section button")?.click())
  expect(host.querySelector('[role="alert"]')).toBeNull()
  const shown = invoke.mock.calls.filter(([, a]) => a.kind === "show")
  expect(shown).toHaveLength(2)
  expect(shown[1][0]).not.toBe(first)
  expect(shown[1][1]).toMatchObject({ url })
})

it("contains browser component exceptions and can remount the tab", async () => {
  const uuid = vi.spyOn(crypto, "randomUUID").mockImplementationOnce(() => {
    throw Error("Tab setup failed")
  })
  try {
    invoke.mockResolvedValue(null)
    await act(async () =>
      show(
        <>
          <span>Chat</span>
          <BrowserView />
        </>,
      ),
    )
    expect(host.querySelector("span")?.textContent).toBe("Chat")
    expect(
      host.querySelector('[role="alert"]')?.getAttribute("data-failure-details"),
    ).toBe("Tab setup failed")
    await act(async () =>
      host.querySelector<HTMLButtonElement>("section button")?.click(),
    )
    expect(host.querySelector('[aria-label="Web address"]')).toBeTruthy()
  } finally {
    uuid.mockRestore()
  }
})

it("clears tab metadata and offers reconnection after the active cloud port disconnects", async () => {
  let disconnect!: () => void
  const lease = {
    localPort: 65123,
    release: vi.fn(),
    closed: new Promise<void>((resolve) => {
      disconnect = resolve
    }),
  }
  const changed = vi.fn()
  invoke.mockResolvedValue(null)
  await act(async () =>
    show(
      <BrowserView
        forwardSource={{ acquire: async () => lease }}
        initialUrl="http://localhost:8080"
        onLocationChange={changed}
      />,
    ),
  )
  await act(async () => disconnect())
  expect(changed).toHaveBeenLastCalledWith(null)
  expect(host.querySelector('[role="alert"]')?.textContent).toContain(
    "Cloud connection closed",
  )
  expect(addressOf(host)).toBe("")
})

it("keeps a forward live across a React failure and restores the last observed URL", async () => {
  const release = vi.fn()
  const acquire = vi.fn(async () => ({
    release,
    localPort: 61721,
    closed: new Promise<void>(() => {}),
  }))
  const first = "http://localhost:3000/a"
  const current = "http://127.0.0.1:61721/b?q=1#c"
  const source = { acquire }
  invoke.mockImplementation(async (_, action) =>
    action.kind === "read"
      ? {
          url: current,
          favicon: null,
          faviconSettled: true,
          title: null,
          audible: false,
          snapshot: null,
          canGoBack: true,
          canGoForward: false,
        }
      : null,
  )
  const render = (invalid: boolean) =>
    act(async () =>
      show(
        <BrowserView
          initialUrl={first}
          forwardSource={source}
          className={
            invalid
              ? ({
                  toString() {
                    throw Error("Tab render failed")
                  },
                } as unknown as string)
              : undefined
          }
        />,
      ),
    )
  await render(false)
  expect(addressOf(host)).toBe(current)
  await render(true)
  expect(host.querySelector('[role="alert"]')?.getAttribute("data-failure-details")).toBe(
    "Tab render failed",
  )
  expect(release).not.toHaveBeenCalled()
  await render(false)
  await act(async () => host.querySelector<HTMLButtonElement>("section button")?.click())
  expect(
    invoke.mock.calls.filter(([, a]) => a.kind === "show").at(-1)?.[1],
  ).toMatchObject({ url: current })
  expect(acquire).toHaveBeenCalledTimes(1)
})

it("hides and retries a failed close using only the failed view's key", async () => {
  let firstClose = true
  const warning = vi.spyOn(console, "warn").mockImplementation(() => {})
  try {
    invoke.mockImplementation(async (_, action) => {
      if (action.kind === "show") throw Error("Browser failed to start")
      if (action.kind === "close" && firstClose) {
        firstClose = false
        throw Error("Close rejected")
      }
      return null
    })
    await act(async () => show(<BrowserView initialUrl="https://gii/" />))
    const key = invoke.mock.calls[0][0]
    expect(invoke.mock.calls.slice(1)).toEqual([
      [key, { kind: "close" }],
      [key, { kind: "place", bounds: null }],
      [key, { kind: "close" }],
    ])
    expect(warning).toHaveBeenCalledWith(expect.any(String), key, expect.any(Error))
  } finally {
    warning.mockRestore()
  }
})

it("discards a native show that finishes after its forwarded listener closes", async () => {
  let disconnect!: () => void
  let shown!: () => void
  const lease = {
    localPort: 65034,
    release: vi.fn(),
    closed: new Promise<void>((resolve) => {
      disconnect = resolve
    }),
  }
  const changed = vi.fn()
  invoke.mockImplementation(async (_, action) => {
    if (action.kind === "show")
      await new Promise<void>((resolve) => {
        shown = resolve
      })
    return null
  })
  await act(async () =>
    show(
      <BrowserView
        initialUrl="http://localhost:8080/app"
        forwardSource={{ acquire: async () => lease }}
        onLocationChange={changed}
      />,
    ),
  )
  expect(shown).toBeDefined()
  await act(async () => {
    disconnect()
    shown()
  })
  expect(changed.mock.calls).toEqual([[null]])
  expect(addressOf(host)).toBe("")
  expect(host.querySelector('[role="alert"]')?.textContent).toContain(
    "Cloud connection closed",
  )
})

it("shows a safe fallback even when the rejected error cannot be inspected", async () => {
  const cause = Object.defineProperty(new Error(), "message", {
    get() {
      throw new Error("Unreadable")
    },
  })
  invoke.mockImplementation(async (_, action) => {
    if (action.kind === "show") throw cause
    return null
  })
  await act(async () => show(<BrowserView initialUrl="https://gii/" />))
  expect(host.querySelector('[role="alert"]')?.getAttribute("data-failure-details")).toBe(
    "The browser could not complete this action.",
  )
})

it("drops a picture taken before the page left its address and came back", async () => {
  const first = "https://a.test/"
  let at = first
  const page = (url: string, snapshot: string | null = null) => ({
    url,
    favicon: null,
    faviconSettled: true,
    title: null,
    audible: false,
    snapshot,
    canGoBack: false,
    canGoForward: false,
  })
  const pending: Array<() => void> = []
  invoke.mockImplementation(async (_, action) => {
    if (action.kind === "read") return page(at)
    if (action.kind === "snapshot") {
      const pictured = at
      return new Promise((done) =>
        pending.push(() => done(page(pictured, "data:image/png;base64,old"))),
      )
    }
    return null
  })
  const pictured = vi.fn()
  const controls = { current: null as BrowserControls | null }
  await act(async () => {
    show(
      <BrowserView
        initialUrl={first}
        onPicture={pictured}
        controlRef={(value) => {
          controls.current = value
        }}
      />,
    )
  })
  const settle = () => act(async () => vi.advanceTimersByTimeAsync(1_000))
  await settle()
  act(() => controls.current?.takePicture?.())
  at = "https://b.test/"
  await settle()
  at = first
  await settle()
  await act(async () => pending.shift()?.())
  expect(pictured).not.toHaveBeenCalled()
  act(() => controls.current?.takePicture?.())
  await act(async () => pending.shift()?.())
  expect(pictured).toHaveBeenCalledWith({
    url: first,
    image: "data:image/png;base64,old",
  })
})

it("reports the page gone when a failed read tears the native view down", async () => {
  let fails = false
  invoke.mockImplementation(async (_, action) => {
    if (action.kind !== "read") return null
    if (fails) throw new Error("native view crashed")
    return {
      url: "https://a.test/",
      favicon: null,
      faviconSettled: true,
      title: null,
      audible: true,
      snapshot: null,
      canGoBack: false,
      canGoForward: false,
    }
  })
  const changed = vi.fn()
  const gone = vi.fn()
  await act(async () => {
    show(
      <BrowserView
        initialUrl="https://a.test/"
        onLocationChange={changed}
        onPageGone={gone}
      />,
    )
  })
  await act(async () => vi.advanceTimersByTimeAsync(1_000))
  expect(changed).toHaveBeenCalledWith(expect.objectContaining({ audible: true }))
  expect(gone).not.toHaveBeenCalled()
  fails = true
  await act(async () => vi.advanceTimersByTimeAsync(1_000))
  expect(gone).toHaveBeenCalled()
})

it("shows a blocked page as a sentence", async () => {
  invoke.mockImplementation(async (_, action) =>
    action.kind === "show"
      ? {
          url: "https://evil.example/",
          favicon: null,
          faviconSettled: false,
          title: null,
          audible: false,
          snapshot: null,
          canGoBack: false,
          canGoForward: false,
          blocked: "This site is blocked.",
        }
      : null,
  )
  await act(async () => {
    show(
      <BrowserView
        initialUrl="https://evil.example/"
        active
        onLocationChange={() => {}}
      />,
    )
  })
  expect(host.textContent).toContain("This site is blocked.")
  expect(host.querySelector("[role='alert']")?.textContent).toBe("This site is blocked.")
  expect(host.textContent?.toLowerCase()).not.toContain("badge")
})

it("[BROWTAB-005|component|lost-out-of-sight] lets a hidden page go when its background read fails, and loads it again on return", async () => {
  let fails = false
  invoke.mockImplementation(async (_, action) => {
    if (action.kind !== "read") return null
    if (fails) throw new Error("native view crashed")
    return {
      url: "https://a.test/",
      favicon: null,
      faviconSettled: true,
      title: null,
      audible: true,
      snapshot: null,
      canGoBack: false,
      canGoForward: false,
    }
  })
  const gone = vi.fn()
  const render = (active: boolean) =>
    act(async () => {
      show(<BrowserView initialUrl="https://a.test/" active={active} onPageGone={gone} />)
    })
  await render(true)
  await act(async () => vi.advanceTimersByTimeAsync(1_000))
  await render(false)
  await act(async () => vi.advanceTimersByTimeAsync(1_500))
  expect(gone).not.toHaveBeenCalled()
  fails = true
  await act(async () => vi.advanceTimersByTimeAsync(1_500))
  expect(gone).toHaveBeenCalled()
  expect(host.querySelector('[role="alert"]')).toBeNull()
  fails = false
  invoke.mockClear()
  await render(true)
  expect(host.querySelector('[role="alert"]')).toBeNull()
  expect(invoke.mock.calls.filter(([, a]) => a.kind === "show")).toHaveLength(1)
})

it("[BROWTAB-005|component|back-before-the-read] loads a page again that stopped while hidden and is shown before that was read, once", async () => {
  let stopped = false
  invoke.mockImplementation(async (_, action) => {
    if (action.kind === "show") return null
    if (stopped && (action.kind !== "place" || action.bounds !== null))
      throw new Error("The browser's page process stopped")
    if (action.kind !== "read") return null
    return {
      url: "https://a.test/deep",
      favicon: null,
      faviconSettled: true,
      title: null,
      audible: false,
      snapshot: null,
      canGoBack: false,
      canGoForward: false,
    }
  })
  const render = (active: boolean) =>
    act(async () => show(<BrowserView initialUrl="https://a.test/" active={active} />))
  const shows = () => invoke.mock.calls.filter(([, a]) => a.kind === "show")
  await render(true)
  await act(async () => vi.advanceTimersByTimeAsync(1_000))
  await render(false)
  stopped = true
  invoke.mockClear()
  await render(true)
  await act(async () => vi.advanceTimersByTimeAsync(2_000))
  expect(shows()).toEqual([
    [expect.any(String), expect.objectContaining({ url: "https://a.test/deep" })],
  ])
  expect(host.querySelector('[role="alert"]')).not.toBeNull()
})

it("starts a private tab as a private view", async () => {
  invoke.mockResolvedValue(null)
  await act(async () =>
    show(<BrowserView initialUrl="https://example.com/secret" privateTab />),
  )
  expect(invoke).toHaveBeenCalledWith(
    expect.any(String),
    expect.objectContaining({
      kind: "show",
      url: "https://example.com/secret",
      private: true,
    }),
  )
})

it("drops the private page instead of opening it in the normal view", async () => {
  const url = "https://example.com/secret?q=1"
  invoke.mockResolvedValue(null)
  const changed = vi.fn()
  await act(async () => show(<BrowserView initialUrl={url} onLocationChange={changed} />))
  const press = () => {
    const button = host.querySelector<HTMLButtonElement>(".workspace-browser-private")
    if (!button) throw Error("Private is missing")
    button.click()
  }
  await act(async () => press())
  expect(invoke).toHaveBeenCalledWith(
    expect.any(String),
    expect.objectContaining({ kind: "show", url, private: true }),
  )
  invoke.mockClear()
  changed.mockClear()
  await act(async () => press())
  expect(invoke.mock.calls.some(([, action]) => action.kind === "show")).toBe(false)
  expect(invoke.mock.calls.some(([, action]) => action.kind === "close")).toBe(true)
  expect(changed).toHaveBeenCalledWith({
    url: "",
    favicon: null,
    title: null,
    audible: false,
  })
  expect(addressOf(host)).toBe("")
})

it("opens the same address privately when Private is turned on before the page opened", async () => {
  const url = "https://example.com/slow"
  invoke.mockImplementation(async (_, action) => {
    if (action.kind === "show" && action.private !== true) await new Promise(() => {})
    return null
  })
  await act(async () => show(<BrowserView initialUrl={url} />))
  await act(async () =>
    host.querySelector<HTMLButtonElement>(".workspace-browser-private")?.click(),
  )
  expect(invoke).toHaveBeenCalledWith(
    expect.any(String),
    expect.objectContaining({ kind: "show", url, private: true }),
  )
  expect(addressOf(host)).toBe(url)
})

describe("a private page never gives its address to a tab that is not private", () => {
  const url = "https://example.com/secret"
  const page = (read: string) => ({
    url: read,
    favicon: null,
    faviconSettled: true,
    title: "Secret",
    audible: false,
    snapshot: null,
    canGoBack: false,
    canGoForward: false,
  })
  const refused = () => Promise.reject(new Error("The page failed"))
  const slow = () => {
    let end = () => {}
    const wait = new Promise<void>((done) => (end = done))
    return { wait, end: () => act(async () => end()) }
  }

  function tab() {
    const held = { url, private: true }
    const leaks: string[] = []
    let props: { active?: boolean; forwardSource?: BrowserForwardSource } = {}
    const draw = () =>
      act(async () =>
        show(
          <BrowserView
            initialUrl={held.url}
            privateTab={held.private}
            onLocationChange={(location) => {
              held.url = location?.url ?? held.url
              if (!held.private && held.url) leaks.push(held.url)
            }}
            onPrivateChange={(priv) => {
              held.private = priv
              if (!priv && held.url) leaks.push(held.url)
            }}
            {...props}
          />,
        ),
      )
    return {
      held,
      leaks,
      draw: (next: typeof props = {}) => {
        props = { ...props, ...next }
        return draw()
      },
      press: () =>
        act(async () =>
          host.querySelector<HTMLButtonElement>(".workspace-browser-private")?.click(),
        ),
    }
  }
  const shownNormally = () =>
    invoke.mock.calls.filter(
      ([, action]) => action.kind === "show" && action.private !== true,
    )
  const pass = () => act(async () => vi.advanceTimersByTimeAsync(1_500))

  async function check(
    native: { show?: () => Promise<unknown>; close?: () => Promise<unknown> },
    then: (at: ReturnType<typeof tab>) => Promise<void>,
  ) {
    invoke.mockClear()
    invoke.mockImplementation(async (_, action) => {
      if (action.kind === "show") await native.show?.()
      if (action.kind === "close") await native.close?.()
      return action.kind === "read" || action.kind === "glance" ? page(url) : null
    })
    const at = tab()
    await at.draw()
    await at.press()
    await at.draw()
    expect(at.held).toEqual({ url: "", private: false })
    await then(at)
    await pass()
    expect(at.leaks).toEqual([])
    expect(shownNormally()).toEqual([])
    expect(at.held).toEqual({ url: "", private: false })
  }

  it("while it is open, also when closing it is slow or refused", async () => {
    const closing = slow()
    await check({ close: () => closing.wait }, async () => {
      await pass()
      await closing.end()
    })
    await act(async () => show(null))
    vi.spyOn(console, "warn").mockImplementation(() => undefined)
    await check({ close: refused }, async () => {})
  })

  it("while it opens, also when that fails and the tab is left and shown again", async () => {
    const opening = slow()
    await check({ show: () => opening.wait }, () => opening.end())
    await act(async () => show(null))
    const failing = slow()
    await check({ show: () => failing.wait.then(refused) }, async (at) => {
      await at.draw({ active: false })
      await failing.end()
      await at.draw({ active: true })
    })
  })

  it("while the computer it comes from changes", async () => {
    const opening = slow()
    await check({ show: () => opening.wait }, async (at) => {
      await at.draw({ forwardSource: { acquire: () => new Promise(() => {}) } })
      await opening.end()
    })
  })

  it("and the tab opens the next address as a normal page", async () => {
    invoke.mockImplementation(async (_, action) =>
      action.kind === "read" ? page("https://next.test/") : null,
    )
    const at = tab()
    await at.draw()
    await at.press()
    await at.draw()
    await enterAddress("next.test")
    expect(at.held).toEqual({ url: "https://next.test/", private: false })
    expect(shownNormally()).toHaveLength(1)
  })
})

function addressOf(root: HTMLElement): string | null {
  const field = root.querySelector<HTMLInputElement>('input[aria-label="Web address"]')
  if (field) return field.value
  return root.querySelector(".browser-address")?.getAttribute("data-url") ?? null
}

it("BROWSERTINT-003 paints the toolbar in the page's colour", async () => {
  const start = "http://localhost:3000/"
  let color: string | null = "#0d1117"
  invoke.mockImplementation(async (_, action) =>
    action.kind === "read"
      ? {
          url: start,
          favicon: null,
          faviconSettled: true,
          title: null,
          color,
          audible: false,
          snapshot: null,
          canGoBack: false,
          canGoForward: false,
        }
      : null,
  )
  await act(async () => {
    show(<BrowserView initialUrl={start} active />)
  })
  await act(async () => vi.advanceTimersByTimeAsync(1_000))
  const toolbar = () => host.querySelector<HTMLElement>(".workspace-browser-toolbar")
  expect(toolbar()?.style.backgroundColor).toBe("rgb(13, 17, 23)")
  expect(toolbar()?.dataset.pageInk).toBe("light")
  color = "#ffffff"
  await act(async () => vi.advanceTimersByTimeAsync(1_000))
  expect(toolbar()?.dataset.pageInk).toBe("dark")
})

it("shows one closable notice, and gives the page the room it takes and gives back", async () => {
  let refused = (_: BrowserBlocked) => {}
  vi.mocked(listenBrowserBlocked).mockImplementation(async (handler) => {
    refused = handler
    return () => {}
  })
  invoke.mockImplementation(async (_, action) =>
    action.kind === "read"
      ? {
          url: "https://a.test/",
          favicon: null,
          faviconSettled: true,
          title: null,
          audible: false,
          snapshot: null,
          canGoBack: false,
          canGoForward: false,
          passkeyAsks: 1,
        }
      : null,
  )
  const notices = () => host.querySelector(".workspace-browser-notices") as Element
  const place = vi
    .spyOn(HTMLElement.prototype, "getBoundingClientRect")
    .mockImplementation(function (this: HTMLElement) {
      const taken = host.querySelector(".workspace-browser-notice") ? 40 : 0
      return this.className === "workspace-browser-page"
        ? new DOMRect(0, 40 + taken, 800, 560 - taken)
        : new DOMRect(0, 0, 800, 600)
    })
  Object.defineProperty(document, "elementFromPoint", {
    configurable: true,
    value: () => host.querySelector(".workspace-browser-page"),
  })
  const placedAt = () => {
    const last = invoke.mock.calls.filter(([, action]) => action.kind === "place").pop()
    const action = last?.[1]
    return action?.kind === "place" ? action.bounds?.top : undefined
  }
  const wait = () => act(async () => vi.advanceTimersByTimeAsync(1_000))
  await act(async () => {
    show(<BrowserView initialUrl="https://a.test/" active onLocationChange={() => {}} />)
  })
  await wait()
  await wait()
  expect(notices().textContent).toContain("Passkeys aren't available in this build.")
  expect(notices().textContent).toContain("Open in your browser")
  expect(placedAt()).toBe(80)

  const key = invoke.mock.calls[0]?.[0] ?? ""
  await act(async () => refused({ key: "another", message: "Not here" }))
  expect(notices().textContent).not.toContain("Not here")
  await act(async () =>
    refused({
      key,
      message: "This page tried to open a blocked address.",
    }),
  )
  expect(notices().childElementCount).toBe(1)
  expect(notices().textContent).toBe("This page tried to open a blocked address.")

  await act(async () =>
    notices().querySelector<HTMLElement>("[aria-label='Dismiss']")?.click(),
  )
  await wait()
  await wait()
  expect(notices().childElementCount).toBe(0)
  expect(placedAt()).toBe(40)
  place.mockRestore()
  Reflect.deleteProperty(document, "elementFromPoint")
})

it("keeps a new page's early refusal, drops the last site's answers, and never takes a blob for the address", async () => {
  let refused = (_: BrowserBlocked) => {}
  vi.mocked(listenBrowserBlocked).mockImplementation(async (handler) => {
    refused = handler
    return () => {}
  })
  let at = "https://a.test/"
  let answers: { prompt: string; answer: "deny" }[] = [
    { prompt: "microphone", answer: "deny" },
  ]
  answerOutsideApp({
    answer: (query) =>
      query.kind === "permissions" ? { kind: "permissions", rows: answers } : null,
    listen: () => () => undefined,
  })
  invoke.mockImplementation(async (_, action) =>
    action.kind === "read" || action.kind === "glance"
      ? {
          url: at,
          favicon: null,
          faviconSettled: true,
          title: null,
          audible: false,
          snapshot: null,
          canGoBack: false,
          canGoForward: false,
        }
      : null,
  )
  const wait = () => act(async () => vi.advanceTimersByTimeAsync(900))
  const moved = vi.fn()
  const text = () => host.querySelector(".workspace-browser-notices")?.textContent
  await act(async () => {
    show(<BrowserView initialUrl={at} active={false} onLocationChange={moved} />)
  })
  await act(async () => {
    show(<BrowserView initialUrl={at} active onLocationChange={moved} />)
  })
  await wait()
  await wait()
  expect(text()).toContain("Microphone denied")

  answers = []
  at = "https://b.test/"
  const key = invoke.mock.calls[0]?.[0] ?? ""
  await act(async () => refused({ key, message: "Refused on b" }))
  await wait()
  expect(moved).toHaveBeenLastCalledWith(expect.objectContaining({ url: at }))
  expect(text()).toBe("Refused on b")
  await act(async () =>
    host.querySelector<HTMLElement>("[aria-label='Dismiss']")?.click(),
  )
  expect(text()).toBe("")

  at = "blob:https://b.test/1"
  await wait()
  await wait()
  expect(moved).toHaveBeenLastCalledWith(
    expect.objectContaining({ url: "https://b.test/" }),
  )
  answerOutsideApp(null)
})

it("shows a typed page only its own answers, though the view is still on the last page", async () => {
  let at = "https://a.test/"
  const asked: string[] = []
  answerOutsideApp({
    answer: (query) => {
      if (query.kind !== "permissions") return null
      asked.push(at)
      const prompt = at === "https://a.test/" ? "microphone" : "camera"
      return { kind: "permissions", rows: [{ prompt, answer: "deny" }] }
    },
    listen: () => () => undefined,
  })
  invoke.mockImplementation(async (_, action) =>
    action.kind === "read" || action.kind === "glance"
      ? {
          url: at,
          favicon: null,
          faviconSettled: true,
          title: null,
          audible: false,
          snapshot: null,
          canGoBack: false,
          canGoForward: false,
        }
      : null,
  )
  const wait = () => act(async () => vi.advanceTimersByTimeAsync(900))
  const text = () => host.querySelector(".workspace-browser-notices")?.textContent
  await act(async () => show(<BrowserView initialUrl={at} active />))
  await wait()
  await wait()
  expect(text()).toContain("Microphone denied")

  await enterAddress("b.test")
  expect(invoke).toHaveBeenCalledWith(
    expect.any(String),
    expect.objectContaining({ kind: "navigate", url: "https://b.test/" }),
  )
  expect(text()).toBe("")
  at = "https://b.test/"
  await wait()
  await wait()
  expect(text()).toContain("Camera denied")
  expect(asked.at(-1)).toBe("https://b.test/")

  at = "about:blank"
  await wait()
  await wait()
  expect(text()).toBe("")
  at = "https://b.test/"
  await wait()
  await wait()
  expect(text()).toContain("Camera denied")
  answerOutsideApp(null)
})

it("[BROWSERMARK-009] keeps a cloud page's own address known in the bar and once parked", async () => {
  vi.useFakeTimers()
  try {
    const passing = "http://127.0.0.1:61721/"
    const changed = vi.fn()
    const source = {
      acquire: async () => ({
        localPort: 61721,
        closed: new Promise<void>(() => {}),
        release: () => {},
      }),
    }
    let at = passing
    invoke.mockImplementation(async (_, action) =>
      action.kind === "read"
        ? {
            url: at,
            favicon: null,
            faviconSettled: true,
            title: null,
            audible: false,
            snapshot: null,
            canGoBack: false,
            canGoForward: false,
          }
        : null,
    )
    const render = (active: boolean) =>
      act(async () =>
        show(
          <BrowserView
            initialUrl="http://localhost:3000/"
            active={active}
            forwardSource={source}
            onLocationChange={changed}
          />,
        ),
      )
    const mark = () => host.querySelector<HTMLButtonElement>(".browser-bookmark")
    await render(true)
    await act(async () => vi.advanceTimersByTimeAsync(2_000))
    expect(changed).toHaveBeenLastCalledWith(
      expect.objectContaining({ url: passing, cloud: "http://localhost:3000/" }),
    )
    expect(mark()?.disabled).toBe(true)
    await render(false)
    await makeRoom()
    expect(changed).toHaveBeenLastCalledWith(
      expect.objectContaining({
        url: passing,
        cloud: "http://localhost:3000/",
        parked: true,
      }),
    )
    await render(true)
    at = "https://docs.test/"
    await act(async () => vi.advanceTimersByTimeAsync(2_000))
    expect(changed.mock.lastCall?.[0]).not.toHaveProperty("cloud")
    expect(mark()?.disabled).toBe(false)
  } finally {
    vi.useRealTimers()
  }
})

it("[BROWSERMARK-009] offers no bookmark of a cloud page while its port is still being opened", async () => {
  invoke.mockResolvedValue(null)
  await act(async () =>
    show(
      <BrowserView
        initialUrl="http://localhost:3000/"
        forwardSource={{ acquire: () => new Promise(() => {}) }}
      />,
    ),
  )
  expect(host.querySelector<HTMLButtonElement>(".browser-bookmark")?.disabled).toBe(true)
})

it("[BROWTAB-003|component|switch-over-room] shows the page a switch picks when both no longer fit, and keeps counting it", async () => {
  const at = new Map<string, string>()
  const open = new Set<string>()
  invoke.mockImplementation(async (key, action) => {
    if (action.kind === "show") {
      at.set(key, action.url)
      open.add(at.get(key) ?? "")
    }
    if (action.kind === "close") open.delete(at.get(key) ?? "")
    if (action.kind !== "read") return null
    const url = at.get(key) ?? ""
    return {
      url,
      favicon: null,
      faviconSettled: true,
      title: null,
      audible: false,
      snapshot: null,
      canGoBack: false,
      canGoForward: false,
      memory: { process: url.charCodeAt(8), used: 600, room: 1_000 },
    }
  })
  const pages = ["https://a.test/", "https://b.test/"]
  const told = vi.fn()
  const render = async (front: string | null) => {
    await act(async () =>
      show(
        pages.map((url) => (
          <BrowserView
            key={url}
            initialUrl={url}
            active={url === front}
            onLocationChange={told}
          />
        )),
      ),
    )
    await act(async () => vi.advanceTimersByTimeAsync(2_000))
  }
  const [a, b] = pages as [string, string]
  await render(b)
  await render(a)
  await render(b)
  expect([...open].sort()).toEqual([a, b])
  expect(told).not.toHaveBeenCalledWith(expect.objectContaining({ parked: true }))
  await render(null)
  expect([...open]).toEqual([b])
})

it("[BROWTAB-005|component|reopened-out-of-sight] raises no failure for a hidden page that signing out loaded again", async () => {
  let fails = false
  invoke.mockImplementation(async (_, action) => {
    if (action.kind !== "read") return null
    if (fails) throw new Error("The browser's page process stopped")
    return {
      url: "https://a.test/",
      favicon: null,
      faviconSettled: true,
      title: null,
      audible: false,
      snapshot: null,
      canGoBack: false,
      canGoForward: false,
    }
  })
  const runtime = createBrowserRuntime()
  const render = (active: boolean) =>
    act(async () =>
      show(
        <BrowserRuntimeProvider runtime={runtime}>
          <BrowserView initialUrl="https://a.test/" active={active} />
        </BrowserRuntimeProvider>,
      ),
    )
  await render(true)
  await act(async () => vi.advanceTimersByTimeAsync(1_000))
  await render(false)
  await act(async () => {
    await runtime.session.signOutAll(async () => ({ kind: "wiped" }))
  })
  await act(async () => vi.advanceTimersByTimeAsync(1_500))
  fails = true
  await act(async () => vi.advanceTimersByTimeAsync(1_500))
  expect(host.querySelector('[role="alert"]')).toBeNull()
  fails = false
  await render(true)
  expect(host.querySelector('[role="alert"]')).toBeNull()
})

async function enterAddress(address: string) {
  await act(async () =>
    host.querySelector<HTMLElement>("button.browser-address")?.click(),
  )
  const field = host.querySelector<HTMLInputElement>(".browser-address input")
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      address,
    )
    field?.dispatchEvent(new Event("input", { bubbles: true }))
  })
  await act(async () => {
    field?.form?.requestSubmit()
    field?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
  })
}

async function letGoAndBack(
  during: (
    render: (active: boolean) => Promise<void>,
    runtime: ReturnType<typeof createBrowserRuntime>,
  ) => Promise<void> = async () => {},
  { fails = false, privateTab = false } = {},
) {
  const runtime = createBrowserRuntime()
  const url = "https://a.test/"
  const answer = {
    url,
    favicon: null,
    faviconSettled: true,
    title: null,
    color: "#e15234" as string | null,
    audible: false,
    snapshot: null as string | null,
    canGoBack: false,
    canGoForward: false,
  }
  let release = () => {}
  invoke.mockImplementation(async (_, action) => {
    if (action.kind === "snapshot") {
      await new Promise<void>((done) => (release = done))
      if (fails) throw new Error("No picture")
      return { ...answer, snapshot: "data:image/jpeg;base64,left" }
    }
    return action.kind === "read" ? answer : null
  })
  const render = (active: boolean) =>
    act(async () =>
      show(
        <BrowserRuntimeProvider runtime={runtime}>
          <BrowserView initialUrl={url} active={active} privateTab={privateTab} />
        </BrowserRuntimeProvider>,
      ),
    )
  await render(true)
  await act(async () => vi.advanceTimersByTimeAsync(1_000))
  await render(false)
  await makeRoom(async () => {
    await during(render, runtime)
    await act(async () => release())
  })
  answer.color = null
  return { render, answer, runtime }
}
const kinds = () => invoke.mock.calls.map(([, action]) => action.kind)
const leftPicture = () => host.querySelector('[data-cover="left-page"]')
const barColor = () =>
  host.querySelector(".workspace-browser-toolbar")?.getAttribute("style") ?? ""

it("[BROWTAB-008|component|return] shows a page that was let go as it was left, with its color, until it moves on", async () => {
  const { render, answer } = await letGoAndBack()
  expect(kinds()).toContain("close")
  expect(invoke).toHaveBeenCalledWith(expect.any(String), {
    kind: "snapshot",
    full: true,
  })
  await render(true)
  expect(leftPicture()?.getAttribute("src")).toBe("data:image/jpeg;base64,left")
  expect(barColor()).toContain("rgb(225, 82, 52)")
  await act(async () => vi.advanceTimersByTimeAsync(2_000))
  expect(leftPicture()).not.toBeNull()
  expect(barColor()).toContain("rgb(225, 82, 52)")
  answer.url = "https://a.test/sign-in"
  await act(async () => vi.advanceTimersByTimeAsync(1_000))
  expect(leftPicture()).toBeNull()
})

it("[BROWTAB-008|component|time] takes the picture away after ten seconds", async () => {
  const { render } = await letGoAndBack()
  await render(true)
  await act(async () => vi.advanceTimersByTimeAsync(9_900))
  expect(leftPicture()).not.toBeNull()
  await act(async () => vi.advanceTimersByTimeAsync(200))
  expect(leftPicture()).toBeNull()
})

it("[BROWTAB-008|component|back-in-time] keeps a page that is shown again while its picture is taken", async () => {
  invoke.mockClear()
  const { render } = await letGoAndBack((render) => render(true))
  expect(leftPicture()).toBeNull()
  expect(invoke.mock.calls.filter(([, a]) => a.kind === "show")).toHaveLength(2)
  await render(false)
  await makeRoom()
  expect(kinds().filter((kind) => kind === "snapshot").length).toBeGreaterThan(1)
})

it("[BROWTAB-008|component|left-again] takes the picture away when the tab is left", async () => {
  const { render } = await letGoAndBack()
  await render(true)
  expect(leftPicture()).not.toBeNull()
  await render(false)
  await render(true)
  expect(leftPicture()).toBeNull()
})

it("[BROWTAB-008|component|typed] takes the picture away when another address is entered", async () => {
  const { render } = await letGoAndBack()
  await render(true)
  await enterAddress("b.test")
  expect(leftPicture()).toBeNull()
})

it("[BROWTAB-008|component|no-picture] lets a page go that cannot be pictured, with nothing in its place", async () => {
  const { render } = await letGoAndBack(undefined, { fails: true })
  expect(kinds()).toContain("close")
  await render(true)
  expect(leftPicture()).toBeNull()
})

it("[BROWTAB-008|component|signed-out] leaves no picture or color of a page after signing out of all sites", async () => {
  const away = await letGoAndBack()
  await act(async () => {
    await away.runtime.session.signOutAll(async () => ({ kind: "wiped" }))
  })
  await away.render(true)
  expect(leftPicture()).toBeNull()
  expect(barColor()).not.toContain("rgb(225, 82, 52)")
})

it("[BROWTAB-008|component|signed-out-while-opening] takes the picture and color away when the person signs out before the page has opened again", async () => {
  const { render, runtime } = await letGoAndBack()
  const each = invoke.getMockImplementation()
  let open = () => {}
  invoke.mockImplementation(async (key, action) => {
    if (action.kind === "show") await new Promise<void>((done) => (open = done))
    return (await each?.(key, action)) ?? null
  })
  await render(true)
  expect(leftPicture()).not.toBeNull()
  await act(async () => {
    await runtime.session.signOutAll(async () => ({
      kind: "refused",
      code: "views-open",
      message: "",
    }))
  })
  expect(leftPicture()).toBeNull()
  expect(barColor()).not.toContain("rgb(225, 82, 52)")
  await act(async () => open())
})

it("[BROWTAB-008|component|left-private-while-opening] takes a private page's picture away before the page has opened again", async () => {
  const { render } = await letGoAndBack(undefined, { privateTab: true })
  const each = invoke.getMockImplementation()
  let open = () => {}
  invoke.mockImplementation(async (key, action) => {
    if (action.kind === "show") await new Promise<void>((done) => (open = done))
    return (await each?.(key, action)) ?? null
  })
  await render(true)
  expect(leftPicture()).not.toBeNull()
  await act(async () =>
    host.querySelector<HTMLButtonElement>(".workspace-browser-private")?.click(),
  )
  expect(leftPicture()).toBeNull()
  await act(async () => open())
})

it("[BROWTAB-008|component|signed-out-while-leaving] keeps no picture asked for before signing out", async () => {
  const kept: unknown[] = []
  const at = await letGoAndBack(async (_, own) => {
    const keep = own.leftPages.keep.bind(own.leftPages)
    own.leftPages.keep = (owner, page) => {
      kept.push(page)
      keep(owner, page)
    }
    await act(async () => {
      await own.session.signOutAll(async () => ({ kind: "wiped" }))
    })
  })
  expect(kept.filter(Boolean)).toEqual([])
  await at.render(true)
  expect(leftPicture()).toBeNull()
})

it("[BROWTAB-008|component|closed] forgets the picture when the tab closes", async () => {
  const { runtime } = await letGoAndBack()
  const forgotten = vi.spyOn(runtime.leftPages, "forget")
  await act(async () => show(null))
  expect(forgotten).toHaveBeenCalled()
})

it("[BROWTAB-008|component|signed-out-in-front] takes the picture away when the person signs out with the page in front", async () => {
  const { render, runtime } = await letGoAndBack()
  await render(true)
  expect(leftPicture()).not.toBeNull()
  await act(async () => {
    await runtime.session.signOutAll(async () => ({ kind: "wiped" }))
  })
  expect(leftPicture()).toBeNull()
  expect(barColor()).not.toContain("rgb(225, 82, 52)")
})

it("[BROWTAB-008|component|left-private] takes a private page's picture away with private browsing", async () => {
  const { render } = await letGoAndBack(undefined, { privateTab: true })
  await render(true)
  expect(leftPicture()).not.toBeNull()
  await act(async () =>
    host.querySelector<HTMLButtonElement>(".workspace-browser-private")?.click(),
  )
  expect(leftPicture()).toBeNull()
})
