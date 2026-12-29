// @vitest-environment jsdom
import { StrictMode, act, useRef } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import { BookmarkButton, type BookmarkControls } from "./bookmark-button"
import { bookmarksInMemory } from "./adapters/window-bookmarks"
import type { BookmarksStore } from "./application/bookmarks"
import { BrowserRuntimeProvider, createBrowserRuntime } from "./browser-runtime"

const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }
const url = "https://docs.test/start"
let previous: boolean | undefined
let host: HTMLElement
let root: ReturnType<typeof createRoot>
let store: BookmarksStore
let runtime: ReturnType<typeof createBrowserRuntime>

beforeEach(() => {
  previous = env.IS_REACT_ACT_ENVIRONMENT
  env.IS_REACT_ACT_ENVIRONMENT = true
  Element.prototype.hasPointerCapture ??= () => false
  Element.prototype.scrollIntoView ??= () => {}
  globalThis.ResizeObserver ??= class {
    observe() {}
    unobserve() {}
    disconnect() {}
  }
  store = bookmarksInMemory()
  runtime = createBrowserRuntime({ bookmarks: store })
  host = document.createElement("main")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
  env.IS_REACT_ACT_ENVIRONMENT = previous
})

const kept = () => store.view().items

function Page({ at = url, active = true }: { at?: string; active?: boolean }) {
  const controls = useRef<BookmarkControls>(null)
  return (
    <>
      <BookmarkButton url={at} title="Start here" active={active} controlRef={controls} />
      <button id="other" onClick={() => controls.current?.open()} />
    </>
  )
}

const show = (props: Parameters<typeof Page>[0] = {}) =>
  act(async () =>
    root.render(
      <StrictMode>
        <BrowserRuntimeProvider runtime={runtime}>
          <Page {...props} />
        </BrowserRuntimeProvider>
      </StrictMode>,
    ),
  )
function must<T>(found: T | null | undefined): T {
  if (found === null || found === undefined) throw new Error("not there")
  return found
}
const button = () => must(host.querySelector<HTMLButtonElement>(".browser-bookmark"))
const card = () => document.querySelector<HTMLElement>(".bookmark-card")
const inCard = <E extends Element>(at: string) => must(card()?.querySelector<E>(at))
const name = () => inCard<HTMLInputElement>("input")
const press = (target: Element, detail = 1) =>
  act(async () => {
    target.dispatchEvent(new Event("pointerdown", { bubbles: true }))
    target.dispatchEvent(new MouseEvent("click", { bubbles: true, detail }))
  })
const type = (input: HTMLInputElement, value: string) =>
  act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      value,
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
const key = (named: string) =>
  act(async () => {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: named, cancelable: true }))
  })
const named = (text: string) =>
  must(
    [...must(card()).querySelectorAll("button")].find(
      (each) => each.textContent === text,
    ),
  )

it("[BROWSERMARK-004] saves on the first press, renames with Done, and stays pressed", async () => {
  await show()
  expect(button().getAttribute("aria-pressed")).toBe("false")
  await press(button())
  expect(card()?.getAttribute("aria-label")).toBe("Bookmark added")
  expect(document.activeElement).toBe(name())
  expect(kept()).toMatchObject([{ url, name: "Start here", folder: null }])
  const { id } = kept()[0]
  await type(name(), "Read later")
  await act(async () => inCard<HTMLFormElement>("form").requestSubmit())
  expect(card()).toBeNull()
  expect(kept()).toEqual([{ id, url, name: "Read later", folder: null }])
  expect(button().getAttribute("aria-pressed")).toBe("true")
})

it("[BROWSERMARK-004] keeps the name on Escape, takes it on a press elsewhere, and never blanks it", async () => {
  await show()
  await press(button())
  await type(name(), "Not this")
  await key("Escape")
  expect(card()).toBeNull()
  expect(kept()[0].name).toBe("Start here")

  await press(must(host.querySelector("#other")))
  expect(card()?.getAttribute("aria-label")).toBe("Edit bookmark")
  await type(name(), "This")
  await press(document.body)
  expect(card()).toBeNull()
  expect(kept()[0].name).toBe("This")

  await press(button())
  await type(name(), "   ")
  await press(button())
  expect(card()).toBeNull()
  expect(kept()[0].name).toBe("This")
})

it("[BROWSERMARK-004] removes the bookmark, and closes the card with its page", async () => {
  await show()
  await press(button())
  await type(name(), "Gone")
  await show({ active: false })
  expect(card()).toBeNull()
  expect(kept()[0].name).toBe("Gone")
  await show()
  expect(card()).toBeNull()
  await press(button())
  await press(named("Remove"))
  expect(card()).toBeNull()
  expect(kept()).toEqual([])
  expect(button().getAttribute("aria-pressed")).toBe("false")
})

it("[BROWSERMARK-004] changes only what was edited, and closes when something covers its page", async () => {
  await show()
  await press(button())
  const [{ id }] = kept()
  await act(async () => store.change([{ kind: "rename", id, name: "Elsewhere" }]))
  await act(async () => host.setAttribute("inert", ""))
  expect(card()).toBeNull()
  expect(kept()[0].name).toBe("Elsewhere")
  host.removeAttribute("inert")
})

it("[BROWSERMARK-004] leaves Escape to an input method that is composing", async () => {
  await show()
  await press(button())
  await act(async () => {
    window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", keyCode: 229 }))
  })
  expect(card()).not.toBeNull()
})

it("[BROWSERMARK-001] offers nothing for a page that cannot be saved", async () => {
  await show({ at: "about:blank" })
  expect(button().disabled).toBe(true)
})

it("[BROWSERMARK-004] files the page in a new folder, and in the one there is of that name", async () => {
  await show()
  for (const at of [url, "https://docs.test/next"]) {
    await show({ at })
    await press(button())
    await act(async () => {
      inCard(".bookmark-card-folder").dispatchEvent(
        new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }),
      )
    })
    const items = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')]
    await act(async () =>
      must(items.find((each) => each.textContent === "New folder…")).click(),
    )
    await type(inCard<HTMLInputElement>('input[placeholder="Folder name"]'), "Reading")
    await act(async () => inCard<HTMLFormElement>("form").requestSubmit())
  }
  const [folder, ...pages] = kept()
  expect(folder).toMatchObject({ name: "Reading", url: null })
  expect(pages.map((each) => each.folder)).toEqual([folder.id, folder.id])
})

it("[BROWSERMARK-004] closes when the focus goes elsewhere, and leaves it there", async () => {
  await show()
  await press(button())
  expect(card()).not.toBeNull()
  const other = must(host.querySelector<HTMLButtonElement>("#other"))
  await act(async () => other.focus())
  expect(card()).toBeNull()
  expect(document.activeElement).toBe(other)
})

it("[BROWSERMARK-004] gives the focus back to what held it before the key", async () => {
  await show()
  const other = must(host.querySelector<HTMLButtonElement>("#other"))
  await act(async () => other.focus())
  await key("b")
  await act(async () => other.click())
  expect(card()?.contains(document.activeElement)).toBe(true)
  await key("Escape")
  expect(card()).toBeNull()
  expect(document.activeElement).toBe(other)
})
