// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClipboardProvider } from "../../conversation"
import { createToasts, Toaster, ToastsProvider } from "../toasts"
import { browserBookmarks } from "./bookmarks"
import { BrowserMenu, type BrowserMenuActions } from "./browser-menu"

const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
const url = "https://docs.test/start"
let previous: boolean | undefined
let host: HTMLElement
let root: ReturnType<typeof createRoot>

beforeEach(() => {
  previous = env.IS_REACT_ACT_ENVIRONMENT
  env.IS_REACT_ACT_ENVIRONMENT = true
  localStorage.clear()
  Element.prototype.hasPointerCapture ??= () => false
  Element.prototype.scrollIntoView ??= () => {}
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  host = document.createElement("main")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  await settle()
  host.remove()
  localStorage.clear()
  Reflect.deleteProperty(navigator, "share")
  env.IS_REACT_ACT_ENVIRONMENT = previous
})

const nothing = () => {}
const settle = () => act(async () => new Promise((done) => setTimeout(done, 20)))

async function open(
  over: Partial<BrowserMenuActions> = {},
  write: (text: string) => Promise<void> = async () => {},
) {
  const actions: BrowserMenuActions = {
    url,
    bookmarkUrl: url,
    title: "Start here",
    onBookmark: nothing,
    onOpenUrl: nothing,
    zoom: 1,
    onZoom: nothing,
    onPrint: nothing,
    onDownloads: nothing,
    private: false,
    onPrivate: nothing,
    onClearData: nothing,
    onOpenInBrowser: nothing,
    onSettings: nothing,
    onReload: nothing,
    onForward: nothing,
    canGoForward: false,
    ready: true,
    onPrepare: nothing,
    ...over,
  }
  const timers = { now: () => 0, after: () => () => undefined }
  await act(async () =>
    root.render(
      <ToastsProvider toasts={createToasts(timers)}>
        <ClipboardProvider write={write}>
          <BrowserMenu {...actions} />
          <Toaster />
        </ClipboardProvider>
      </ToastsProvider>,
    ),
  )
  const more = host.querySelector<HTMLElement>(".workspace-browser-more")
  await act(async () => more?.focus())
  await key(more, "Enter")
  await settle()
}

const key = (target: Element | null, named: string) =>
  act(async () => {
    target?.dispatchEvent(
      new KeyboardEvent("keydown", { key: named, bubbles: true, cancelable: true }),
    )
  })
const item = (text: string) =>
  [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find((each) =>
    each.textContent?.startsWith(text),
  )
const choose = (text: string) => act(async () => item(text)?.click())

it("[BROWSERMARK-004] bookmarks this page from More", async () => {
  const onBookmark = vi.fn()
  await open({ onBookmark })
  await choose("Bookmark this page")
  expect(onBookmark).toHaveBeenCalledTimes(1)
})

it("[BROWSERMARK-005] lists every bookmark by folder and opens the one chosen", async () => {
  browserBookmarks.save("https://one.test/", "One")
  const two = browserBookmarks.save("https://two.test/", "Two")
  if (two.kind !== "added") throw new Error(two.kind)
  browserBookmarks.change(two.bookmark.id, { folder: "Reading" })
  const onOpenUrl = vi.fn()
  await open({ onOpenUrl })
  await key(item("Bookmarks") ?? null, "ArrowRight")
  const list = document.querySelector(".workspace-browser-bookmarks")
  expect(list?.textContent).toBe("BookmarksOneReadingTwo")
  await choose("Two")
  expect(onOpenUrl).toHaveBeenCalledWith("https://two.test/")
})

it("[BROWSERMARK-009] offers no bookmark of a passing address", async () => {
  await open({ bookmarkUrl: "" })
  expect(item("Bookmark this page")?.hasAttribute("data-disabled")).toBe(true)
  expect(item("Copy link")?.hasAttribute("data-disabled")).toBe(false)
})

it("[BROWSERMARK-010] copies the link, and says when it could not", async () => {
  const write = vi.fn(async () => {})
  await open({}, write)
  await choose("Copy link")
  expect(write).toHaveBeenCalledWith(url)
  await open({}, async () => Promise.reject(new Error("refused")))
  await choose("Copy link")
  expect(host.textContent).toContain("Couldn’t copy the link")
})

it("[BROWSERMARK-010] shares only where the system can, and a cancelled share is no failure", async () => {
  await open()
  expect(item("Share…")).toBeUndefined()
  await key(document.activeElement, "Escape")
  const share = vi.fn(async () => Promise.reject(new DOMException("no", "AbortError")))
  Object.defineProperty(navigator, "share", { value: share, configurable: true })
  await open()
  await choose("Share…")
  expect(share).toHaveBeenCalledWith({ url, title: "Start here" })
  expect(host.textContent).not.toContain("Couldn’t share")
})
