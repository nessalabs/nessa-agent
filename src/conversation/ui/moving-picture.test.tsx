// @vitest-environment jsdom
import { act, StrictMode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { MovingPicture } from "./moving-picture"

Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true })

let host: HTMLDivElement
let root: Root
let sees: ((isIntersecting: boolean) => void)[] = []
let system: { matches: boolean; changed: Set<() => void> }
const drawn = vi.fn()
const freed = vi.fn()

const pretendGl = () =>
  new Proxy(
    {
      drawArrays: drawn,
      getProgramParameter: () => true,
      getExtension: () => ({ loseContext: freed }),
      getAttribLocation: () => 0,
    } as Record<string, unknown>,
    { get: (known, name: string) => known[name] ?? (() => ({})) },
  )

beforeEach(() => {
  vi.useFakeTimers({
    toFake: ["requestAnimationFrame", "cancelAnimationFrame", "performance"],
  })
  sees = []
  system = { matches: false, changed: new Set() }
  vi.stubGlobal("matchMedia", () => ({
    get matches() {
      return system.matches
    },
    addEventListener: (_: string, changed: () => void) => system.changed.add(changed),
    removeEventListener: (_: string, changed: () => void) =>
      system.changed.delete(changed),
  }))
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(told: (entries: { isIntersecting: boolean }[]) => void) {
        sees.push((isIntersecting) => told([{ isIntersecting }]))
      }
      observe() {}
      disconnect() {}
    },
  )
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      disconnect() {}
    },
  )
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(320)
  vi.spyOn(HTMLElement.prototype, "clientHeight", "get").mockReturnValue(160)
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockImplementation(
    () => pretendGl() as never,
  )
  host = document.body.appendChild(document.createElement("div"))
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  delete document.documentElement.dataset.motion
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  drawn.mockClear()
  freed.mockClear()
  vi.useRealTimers()
})

const show = () =>
  act(async () =>
    root.render(
      <StrictMode>
        <MovingPicture fragment="" aim={[0, 0]} />
      </StrictMode>,
    ),
  )
const seen = (isSeen: boolean) => act(async () => sees.at(-1)?.(isSeen))
const canvases = () => host.querySelectorAll("canvas").length
const drawsInASecond = async () => {
  drawn.mockClear()
  await act(async () => void vi.advanceTimersByTime(1_000))
  return drawn.mock.calls.length
}

it("has a surface and moves only while it is seen (CHATVIEW-040)", async () => {
  await show()
  expect(canvases()).toBe(0)
  await seen(true)
  expect(canvases()).toBe(1)
  const draws = await drawsInASecond()
  expect(draws).toBeGreaterThan(15)
  expect(draws).toBeLessThanOrEqual(31)
  await seen(false)
  expect([canvases(), freed.mock.calls.length, await drawsInASecond()]).toEqual([0, 1, 0])
  await seen(true)
  await act(async () => root.render(null))
  expect([canvases(), freed.mock.calls.length, await drawsInASecond()]).toEqual([0, 2, 0])
})

it("stands still when less motion is asked for, in Nessa before the computer (CHATVIEW-040)", async () => {
  const ask = (motion: string) =>
    act(async () => void (document.documentElement.dataset.motion = motion))
  await show()
  await seen(true)
  expect(await drawsInASecond()).toBeGreaterThan(0)
  await act(async () => {
    system.matches = true
    system.changed.forEach((changed) => changed())
  })
  expect(await drawsInASecond()).toBe(0)
  await ask("full")
  expect(await drawsInASecond()).toBeGreaterThan(0)
  await ask("reduced")
  expect(await drawsInASecond()).toBe(0)
  expect(canvases()).toBe(1)
})

it("shows the plain colour once its surface is lost, until it comes back on screen (CHATVIEW-040)", async () => {
  await show()
  await seen(true)
  await act(
    async () =>
      void host.querySelector("canvas")?.dispatchEvent(new Event("webglcontextlost")),
  )
  expect([canvases(), await drawsInASecond()]).toEqual([0, 0])
  await seen(false)
  await seen(true)
  expect(canvases()).toBe(1)
})
