// @vitest-environment jsdom
import { act, Suspense, type ComponentType } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { lazySurface, SurfaceBoundary, type SurfaceModule } from "./lazy-surface"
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
  expect(surface.load()).toEqual({ kind: "ready", attempt: 1 })
})

it("draws a preloaded surface in the same commit, without waiting", async () => {
  const surface = lazySurface("Word", () => Promise.resolve(module))
  await surface.preload()
  draw(surface.Surface)
  expect(host.querySelector("[data-waiting]")).toBeNull()
  expect(host.querySelector("[data-word]")?.textContent).toBe("ready")
})

it("says a failed load in its place, and loads again only when asked", async () => {
  const first = deferred()
  const second = deferred()
  const importModule = vi
    .fn<() => SurfaceModule<{ word: string }>>()
    .mockReturnValueOnce(first.promise)
    .mockReturnValueOnce(second.promise)
  const surface = lazySurface("Word", importModule)
  draw(surface.Surface)
  await act(async () => first.reject(new TypeError("Failed to fetch")))
  const failure = await settled('[data-surface-load="failed"]')
  expect(failure?.textContent).toContain("didn't load")
  expect(importModule).toHaveBeenCalledTimes(1)
  draw(surface.Surface)
  expect(importModule).toHaveBeenCalledTimes(1)
  const retry = [...host.querySelectorAll("button")].find((button) =>
    button.textContent?.includes("Try again"),
  )
  act(() => retry?.click())
  expect(importModule).toHaveBeenCalledTimes(2)
  await act(async () => second.resolve(module))
  expect((await settled("[data-word]"))?.textContent).toBe("ready")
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
