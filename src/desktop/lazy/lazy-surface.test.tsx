// @vitest-environment jsdom
import { act, Suspense, type ComponentType } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClipboardProvider } from "../../conversation"
import {
  lazySurface,
  SurfaceBoundary,
  WindowFailureLog,
  WindowReload,
  windowFailure,
  type SurfaceModule,
  type WindowFailure,
} from "./lazy-surface"
import { everySurface } from "./surface-registry"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  vi.spyOn(console, "error").mockImplementation(() => {})
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
  vi.restoreAllMocks()
})

function deferred() {
  let resolve!: (module: { default: ComponentType<{ word: string }> }) => void
  let reject!: (cause: unknown) => void
  const promise: SurfaceModule<{ word: string }> = new Promise((done, fail) => {
    resolve = done
    reject = fail
  })
  return { promise, resolve, reject }
}

async function settled(selector: string) {
  for (let tries = 0; tries < 50 && !host.querySelector(selector); tries += 1)
    await act(() => new Promise((done) => setTimeout(done, 20)))
  return host.querySelector(selector)
}

const Word = ({ word }: { word: string }) => <p data-word>{word}</p>
const module = { default: Word }

function draw(Surface: ComponentType<{ word: string }>) {
  act(() =>
    root.render(
      <SurfaceBoundary place="inline">
        <Suspense fallback={<span data-waiting />}>
          <Surface word="ready" />
        </Suspense>
      </SurfaceBoundary>,
    ),
  )
}

it("waits behind its boundary, then draws the loaded surface, loading it once", async () => {
  const load = deferred()
  const importModule = vi.fn(() => load.promise)
  const surface = lazySurface("Word", importModule)
  draw(surface.Surface)
  expect(host.querySelector("[data-waiting]")).not.toBeNull()
  void surface.preload()
  await act(async () => load.resolve(module))
  expect((await settled("[data-word]"))?.textContent).toBe("ready")
  expect(importModule).toHaveBeenCalledTimes(1)
  expect(surface.load()).toEqual({ kind: "ready" })
})

it("draws a preloaded surface in the same commit, without waiting", async () => {
  const surface = lazySurface("Word", () => Promise.resolve(module))
  await surface.preload()
  draw(surface.Surface)
  expect(host.querySelector("[data-waiting]")).toBeNull()
  expect(host.querySelector("[data-word]")?.textContent).toBe("ready")
})

it("says a failed load in its place, never loads it again in this window, and Try again reloads the window", async () => {
  const first = deferred()
  const importModule = vi.fn(() => first.promise)
  const reload = vi.fn()
  const surface = lazySurface("Word", importModule)
  const drawWithReload = (key = "first") =>
    act(() =>
      root.render(
        <WindowReload.Provider value={reload}>
          <SurfaceBoundary key={key} place="inline">
            <Suspense fallback={<span data-waiting />}>
              <surface.Surface word="ready" />
            </Suspense>
          </SurfaceBoundary>
        </WindowReload.Provider>,
      ),
    )
  drawWithReload()
  await act(async () => first.reject(new TypeError("Failed to fetch")))
  const failure = await settled('[data-surface-load="failed"]')
  expect(failure?.textContent).toContain("Couldn’t load")
  expect(surface.load()).toEqual({ kind: "failed" })
  drawWithReload("fresh")
  expect(host.querySelector('[data-surface-load="failed"]')).not.toBeNull()
  await surface.preload()
  const retry = [...host.querySelectorAll("button")].find((button) =>
    button.textContent?.includes("Try again"),
  )
  act(() => retry?.click())
  expect(reload).toHaveBeenCalledTimes(1)
  expect(importModule).toHaveBeenCalledTimes(1)
  expect(surface.load()).toEqual({ kind: "failed" })
})

it("draws a surface that crashed again when Try again is pressed, without reloading the window", () => {
  let broken = true
  const Flaky = () => {
    if (broken) throw new Error("broken")
    return <p data-word>fine</p>
  }
  const reload = vi.fn()
  act(() =>
    root.render(
      <WindowReload.Provider value={reload}>
        <SurfaceBoundary place="inline">
          <Flaky />
        </SurfaceBoundary>
      </WindowReload.Provider>,
    ),
  )
  broken = false
  const retry = [...host.querySelectorAll("button")].find((button) =>
    button.textContent?.includes("Try again"),
  )
  act(() => retry?.click())
  expect(host.querySelector("[data-word]")?.textContent).toBe("fine")
  expect(reload).not.toHaveBeenCalled()
})

it("keeps a surface that throws while drawing to its own place", () => {
  const Broken = () => {
    throw new Error("broken")
  }
  act(() =>
    root.render(
      <div>
        <p data-beside>still here</p>
        <SurfaceBoundary place="inline">
          <Broken />
        </SurfaceBoundary>
      </div>,
    ),
  )
  expect(host.querySelector('[data-surface-load="crashed"]')).not.toBeNull()
  expect(host.querySelector("[data-beside]")).not.toBeNull()
})

it("leaves a decoration's own space when it does not load, and logs it once", async () => {
  const record = vi.fn((_failure: WindowFailure) => Promise.resolve())
  const surface = lazySurface<{ word: string }>("Picture", () =>
    Promise.reject(new Error("offline")),
  )
  act(() =>
    root.render(
      <WindowFailureLog.Provider value={record}>
        <SurfaceBoundary place="decoration" fallback={<span data-empty />}>
          <Suspense fallback={<span data-waiting />}>
            <surface.Surface word="ready" />
          </Suspense>
        </SurfaceBoundary>
      </WindowFailureLog.Provider>,
    ),
  )
  expect(await settled("[data-empty]")).not.toBeNull()
  expect(host.querySelector("[role=alert], button")).toBeNull()
  expect(record).toHaveBeenCalledTimes(1)
  expect(record.mock.calls[0]?.[0].message).toBe("Picture did not load")
})

it("is listed for preloading once it is made", () => {
  const surface = lazySurface("Word", () => Promise.resolve(module))
  expect(everySurface()).toContainEqual(expect.objectContaining({ load: surface.load }))
})

it("lets a failed overlay be closed by its button or Escape, and offers no Close where nothing closes", () => {
  const Broken = () => {
    throw new Error("broken")
  }
  const onClose = vi.fn()
  const drawBroken = (close: (() => void) | null) =>
    act(() =>
      root.render(
        close ? (
          <SurfaceBoundary place="overlay" onClose={close}>
            <Broken />
          </SurfaceBoundary>
        ) : (
          <SurfaceBoundary place="inline">
            <Broken />
          </SurfaceBoundary>
        ),
      ),
    )
  const closeButton = () =>
    [...host.querySelectorAll("button")].find((button) => button.textContent === "Close")

  drawBroken(onClose)
  act(() => closeButton()?.click())
  expect(onClose).toHaveBeenCalledTimes(1)

  act(() => root.unmount())
  root = createRoot(host)
  drawBroken(onClose)
  act(() => {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))
  })
  expect(onClose).toHaveBeenCalledTimes(2)

  act(() => root.unmount())
  root = createRoot(host)
  drawBroken(null)
  expect(closeButton()).toBeUndefined()
  act(() => {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }))
  })
  expect(onClose).toHaveBeenCalledTimes(2)
})

it("draws an overlay's failure over the whole window, not in the layout's flow", () => {
  const Broken = () => {
    throw new Error("broken")
  }
  act(() =>
    root.render(
      <SurfaceBoundary place="overlay" onClose={() => {}}>
        <Broken />
      </SurfaceBoundary>,
    ),
  )
  const failure = host.querySelector('[data-surface-place="overlay"]')
  expect(failure?.classList.contains("desktop-surface-failure-overlay")).toBe(true)
})

it("copies the failure's details and keeps them in the window failure log once", async () => {
  const Broken = () => {
    throw new TypeError("Cannot read properties of undefined (reading 'body')")
  }
  const copied: string[] = []
  const recorded: WindowFailure[] = []
  act(() =>
    root.render(
      <WindowFailureLog.Provider
        value={(failure) => {
          recorded.push(failure)
          return Promise.resolve()
        }}
      >
        <ClipboardProvider
          write={(text) => {
            copied.push(text)
            return Promise.resolve()
          }}
        >
          <SurfaceBoundary place="inline">
            <Broken />
          </SurfaceBoundary>
        </ClipboardProvider>
      </WindowFailureLog.Provider>,
    ),
  )
  const copy = host.querySelector<HTMLButtonElement>("[data-error-copy]")
  expect(copy?.getAttribute("aria-label")).toBe("Copy error details")
  await act(async () => copy?.click())
  expect(copy?.getAttribute("aria-label")).toBe("Copied")
  expect(copied).toHaveLength(1)
  expect(copied[0]).toMatch(
    /^TypeError: Cannot read properties of undefined \(reading 'body'\)/,
  )
  expect(copied[0]?.split("TypeError: Cannot read").length).toBe(2)
  expect(copied[0]).toContain("Drawn in:")
  expect(copied[0]).toContain("Broken")
  expect(recorded).toEqual([
    {
      message: "Cannot read properties of undefined (reading 'body')",
      details: copied[0],
    },
  ])
})

it("draws its card and says so when the failure log refuses", async () => {
  const Broken = () => {
    throw new Error("broken")
  }
  const said = vi.mocked(console.error)
  await act(async () =>
    root.render(
      <WindowFailureLog.Provider value={() => Promise.reject(new Error("no host"))}>
        <SurfaceBoundary place="inline">
          <Broken />
        </SurfaceBoundary>
      </WindowFailureLog.Provider>,
    ),
  )
  expect(host.querySelector('[data-surface-load="crashed"]')).not.toBeNull()
  expect(said).toHaveBeenCalledWith(
    "[nessa] the host did not keep the window failure",
    expect.objectContaining({ message: "no host" }),
  )
})

it("offers no copy where there is no clipboard", () => {
  const Broken = () => {
    throw new Error("broken")
  }
  act(() =>
    root.render(
      <SurfaceBoundary place="inline">
        <Broken />
      </SurfaceBoundary>,
    ),
  )
  expect(host.querySelector('[data-surface-load="crashed"]')).not.toBeNull()
  expect(host.querySelector("[data-error-copy]")).toBeNull()
})

it("writes any thrown value, follows causes without looping, and stops at a depth", () => {
  expect(windowFailure("plain words")).toEqual({
    message: "plain words",
    details: "plain words",
  })
  const outer = new Error("outer", { cause: new RangeError("inner") })
  expect(windowFailure(outer).details).toContain("Caused by: RangeError: inner")
  const looped = new Error("looped")
  looped.cause = looped
  expect(windowFailure(looped).details).not.toContain("Caused by")
  let chain: Error = new Error("deepest")
  for (let depth = 0; depth < 20; depth++)
    chain = new Error(`level ${depth}`, { cause: chain })
  expect(windowFailure(chain).details.split("Caused by:").length - 1).toBe(5)
  const odd = new Error("x")
  Object.defineProperty(odd, "message", { value: 42 })
  expect(windowFailure(odd).message).toBe("42")
  const unprintable = Object.create(null) as object
  expect(windowFailure(unprintable).message).toBe(
    "(a value that cannot be written as text)",
  )
})

it("draws an overlay's failure in the layer its surface was given", async () => {
  const layer = document.createElement("div")
  document.body.append(layer)
  const surface = lazySurface<{ word: string }>("Word", () =>
    Promise.reject(new TypeError("no")),
  )
  const close = vi.fn()
  await surface.preload()
  await act(async () =>
    root.render(
      <SurfaceBoundary place="overlay" onClose={close} container={layer}>
        <Suspense fallback={null}>
          <surface.Surface word="ready" />
        </Suspense>
      </SurfaceBoundary>,
    ),
  )
  await vi.waitFor(() =>
    expect(layer.querySelector('[data-surface-load="failed"]')).not.toBeNull(),
  )
  expect(host.querySelector("[data-surface-load]")).toBeNull()
  layer.remove()
})
