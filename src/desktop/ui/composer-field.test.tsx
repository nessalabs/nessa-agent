// @vitest-environment jsdom
import { act, startTransition, useLayoutEffect } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import type { ComposerFieldProps } from "./composer-field"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

const front = { is: true }
const inFront = () => front.is

const taken: { focus: boolean; value: string }[] = []
const roomAtSwap: string[] = []
const drawnAfterBox: boolean[] = []
vi.mock("./composer-editor", () => ({
  default: function Editor({
    takesFocus,
    value,
  }: ComposerFieldProps & { takesFocus: { current: boolean } }) {
    drawnAfterBox.push(taken.length > 0 || shown() !== null)
    useLayoutEffect(() => {
      taken.push({ focus: takesFocus.current, value })
      roomAtSwap.push(host.style.minHeight)
    })
    return <div data-editor>{value}</div>
  },
}))

let host: HTMLDivElement
let root: Root
let field: typeof import("./composer-field")
let surface: typeof import("./composer-editor-surface").composerEditorSurface

const render = (value: string) =>
  root.render(
    <field.FrontPaneContext value={inFront}>
      <div className="desktop-composer-body">
        <field.ComposerField
          value={value}
          onChange={() => {}}
          placeholder="Message"
          onPaste={() => {}}
          onKeyDown={() => {}}
        />
      </div>
    </field.FrontPaneContext>,
  )
const show = (value: string) => act(() => render(value))

beforeEach(async () => {
  vi.resetModules()
  taken.length = 0
  roomAtSwap.length = 0
  drawnAfterBox.length = 0
  front.is = true
  field = await import("./composer-field")
  surface = (await import("./composer-editor-surface")).composerEditorSurface
  host = document.createElement("div")
  host.className = "desktop-composer"
  document.body.append(host)
  root = createRoot(host)
  show("hello there")
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

const shown = () => host.querySelector("textarea")
const box = () => {
  const textarea = shown()
  if (!textarea) throw new Error("the text box is gone")
  return textarea
}
const load = () => act(() => surface.preload())

it("gives its place to the editor with the draft it had", async () => {
  await load()
  expect(shown()).toBeNull()
  expect(taken[0]).toEqual({ focus: false, value: "hello there" })
})

it("keeps its room until the editor is laid out, so nothing around it moves", async () => {
  Object.defineProperty(host, "offsetHeight", { value: 87 })
  await load()
  expect(roomAtSwap[0]).toBe("87px")
  expect(host.style.minHeight).toBe("")
})

it("draws the editor in an update of its own, never in a slow one it would not survive", async () => {
  await load()
  act(() => root.unmount())
  root = createRoot(host)
  taken.length = 0
  drawnAfterBox.length = 0
  act(() => startTransition(() => render("a draft")))
  expect(taken[0]).toEqual({ focus: false, value: "a draft" })
  expect(drawnAfterBox[0]).toBe(true)
  expect(shown()).toBeNull()
})

const type = (text: string) =>
  act(() => {
    Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(
      box(),
      text,
    )
    box().dispatchEvent(new Event("input", { bubbles: true }))
  })

it("stays with a draft begun in it, also when it is left for a moment", async () => {
  act(() => box().focus())
  await load()
  expect(shown()).not.toBeNull()
  act(() => box().blur())
  expect(shown()).not.toBeNull()
})

it("hands the focus on once its message is sent, in the pane in front only", async () => {
  act(() => box().focus())
  await load()
  show("")
  expect(taken[0]).toEqual({ focus: true, value: "" })
})

it("leaves the focus to the pane that took over", async () => {
  act(() => box().focus())
  await load()
  front.is = false
  show("")
  expect(taken[0]).toEqual({ focus: false, value: "" })
})

it("stays when the person emptied it, who can still undo that", async () => {
  act(() => box().focus())
  await load()
  type("")
  show("")
  expect(shown()).not.toBeNull()
  type("again")
  show("again")
  show("")
  expect(shown()).toBeNull()
})

it("waits for the focus to come back to an empty box it was taken from", async () => {
  show("")
  act(() => box().focus())
  act(() => box().blur())
  await load()
  expect(shown()).not.toBeNull()
  act(() => box().focus())
  expect(taken[0]).toEqual({ focus: true, value: "" })
})

it("stays once it was scrolled", async () => {
  act(() => box().dispatchEvent(new Event("scroll")))
  await load()
  expect(shown()).not.toBeNull()
})

it("stays until an input method has finished its word", async () => {
  show("")
  const composition = (type: string) =>
    act(() => box().dispatchEvent(new CompositionEvent(type, { bubbles: true })))
  composition("compositionstart")
  await load()
  expect(shown()).not.toBeNull()
  composition("compositionend")
  expect(shown()).toBeNull()
})
