// @vitest-environment jsdom
import { act, useState } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import {
  BrowserRuntimeProvider,
  createBrowserRuntime,
} from "../../../browser/browser-runtime"
import { rememberOrigin } from "../../adapters/dom/link-origin"
import { useLinkFlight } from "./use-link-flight"

let root: Root
let link: HTMLElement
let finish: (() => void)[]
let cover: (covered: boolean) => void
let askClose: () => void
const close = vi.fn()
const runtime = createBrowserRuntime()

const coverPage = () => new Promise<boolean>((resolve) => (cover = resolve))

function PopUp() {
  const [panel, setPanel] = useState<HTMLElement | null>(null)
  const flight = useLinkFlight({ id: "a", panel, coverPage, close })
  askClose = flight.askClose
  return (
    <div data-slot="focus-view-overlay">
      <div
        ref={setPanel}
        style={{
          ["--link-flight-out" as string]: "1ms",
          ["--link-flight-back" as string]: "1ms",
          ["--link-flight-wait" as string]: "300ms",
        }}
      >
        <div data-slot="focus-view-surface" />
      </div>
    </div>
  )
}

const overlay = () =>
  document.querySelector('[data-slot="focus-view-overlay"]') as HTMLElement
const copies = () => document.querySelectorAll("[data-link-flight]").length
const land = () => act(async () => finish.splice(0).forEach((done) => done()))
const open = async () => {
  rememberOrigin("a", link, { x: 110, y: 60 })
  await act(async () =>
    root.render(
      <BrowserRuntimeProvider runtime={runtime}>
        <PopUp />
      </BrowserRuntimeProvider>,
    ),
  )
}

beforeEach(() => {
  vi.useFakeTimers()
  document.body.innerHTML = "<a href='https://one.test/'>one</a><main></main>"
  link = document.querySelector("a") as HTMLElement
  link.getClientRects = () => [new DOMRect(100, 50, 40, 20)] as unknown as DOMRectList
  finish = []
  Element.prototype.animate = vi.fn(
    () =>
      ({
        finished: new Promise<void>((resolve) => finish.push(resolve)),
        cancel: () => {},
      }) as unknown as Animation,
  )
  root = createRoot(document.querySelector("main") as HTMLElement)
  close.mockClear()
})

afterEach(async () => {
  await act(async () => root.unmount())
  Reflect.deleteProperty(Element.prototype, "animate")
  vi.useRealTimers()
})

it("[LINKPOP-008|component|covered] waits for the page's picture, then closes and flies back", async () => {
  await open()
  await land()
  askClose()
  expect(close).not.toHaveBeenCalled()
  await act(async () => cover(true))
  expect(close).toHaveBeenCalledOnce()
  expect(copies()).toBe(1)
})

it("[LINKPOP-008|component|late-picture] closes without flying when the picture is late, and ignores it afterwards", async () => {
  await open()
  await land()
  askClose()
  await act(async () => vi.advanceTimersByTime(300))
  expect(close).toHaveBeenCalledOnce()
  await act(async () => cover(true))
  expect(close).toHaveBeenCalledOnce()
  expect(copies()).toBe(0)
})

it("[LINKPOP-008|component|asked-twice] closes at once when asked again while it waits", async () => {
  await open()
  await land()
  askClose()
  askClose()
  expect(close).toHaveBeenCalledOnce()
  expect(copies()).toBe(0)
})

it("[LINKPOP-008|component|turned] turns back at once when closed while it grows", async () => {
  await open()
  askClose()
  expect(close).toHaveBeenCalledOnce()
  expect(copies()).toBe(1)
})

it("[LINKPOP-008|component|held] starts only when the page beneath lets go, and closes without flying before that", async () => {
  const holds = runtime.overlays.listen(() => runtime.overlays.hold("pane", [overlay()]))
  await open()
  expect(finish.length).toBe(0)
  askClose()
  expect(close).toHaveBeenCalledOnce()
  expect(copies()).toBe(0)
  holds()
  runtime.overlays.hold("pane", [])
})
