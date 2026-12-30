// @vitest-environment jsdom
import { act } from "react"
import { createPortal } from "react-dom"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { listedModels } from "../../test/listed-models"
import { ClockProvider } from "../../clock"
import { Composer } from "./composer"
import type { ComposerDictation } from "./composer-dictation"

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  HTMLCanvasElement.prototype.getContext = (() => null) as never
  Element.prototype.scrollIntoView = () => Promise.resolve() as never
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const acts = () => ({
  press: vi.fn<(at: number) => void>(),
  cancel: vi.fn(),
  undo: vi.fn<() => number | null>(() => null),
})
const listening = (done: () => void) => ({
  phase: "listening" as const,
  at: 4,
  heard: { settled: "now", open: "" },
  startedAt: 0,
  level: () => 0,
  done,
})

const show = (dictation: ComposerDictation, text = "Open", onSend = vi.fn()) =>
  act(async () =>
    root.render(
      <ClockProvider now={() => 0} elapsed={() => 0}>
        <Composer
          page={false}
          text={text}
          onTextChange={() => {}}
          onSend={onSend}
          model={undefined}
          models={listedModels()}
          dictation={dictation}
        />
      </ClockProvider>,
    ),
  )
const found = <Element extends HTMLElement>(selector: string): Element => {
  const element = host.querySelector<Element>(selector)
  if (!element) throw new Error(`nothing is drawn as ${selector}`)
  return element
}
const button = (label: string) =>
  found<HTMLButtonElement>(`button[aria-label="${label}"]`)
const heard = () => found(".desktop-composer-heard")
const field = () => found<HTMLTextAreaElement>("textarea")
const key = async (on: HTMLElement, init: KeyboardEventInit) => {
  const event = new KeyboardEvent("keydown", {
    bubbles: true,
    cancelable: true,
    ...init,
  })
  await act(async () => void on.dispatchEvent(event))
  return event
}

it("lets Return press Cancel, and is Done only on the words", async () => {
  const done = vi.fn()
  await show({ ...acts(), ...listening(done) })
  const onCancel = await key(button("Cancel"), { key: "Enter" })
  expect(onCancel.defaultPrevented).toBe(false)
  expect(done).not.toHaveBeenCalled()
  await key(heard(), { key: "Enter", shiftKey: true })
  expect(done).not.toHaveBeenCalled()
  await key(heard(), { key: "Enter" })
  expect(done).toHaveBeenCalledOnce()
})

it.each(["Done", "Cancel"])(
  "gives the cursor back after a click on %s that focused nothing",
  async (label) => {
    const calls = acts()
    await show({ ...calls, ...listening(vi.fn()) })
    expect(document.activeElement).toBe(document.body)
    await act(async () => button(label).click())
    expect(document.activeElement).toBe(heard())
    await show({ ...calls, phase: "idle" }, label === "Done" ? "Open now" : "Open")
    expect(document.activeElement).toBe(field())
    expect(field().selectionStart).toBe(label === "Done" ? 8 : 4)
  },
)

it("leaves the cursor where the person took it", async () => {
  const calls = acts()
  const elsewhere = document.createElement("input")
  document.body.append(elsewhere)
  await show({ ...calls, ...listening(vi.fn()) })
  await act(async () => button("Done").click())
  await act(async () => elsewhere.focus())
  await show({ ...calls, phase: "idle" }, "Open now")
  expect(document.activeElement).toBe(elsewhere)
  elsewhere.remove()
})

it("[DICTATE-001|unit|undo-after-cancel] undoes a Cancel before it undoes typing", async () => {
  const calls = acts()
  await show({ ...calls, phase: "idle" })
  const typing = await key(field(), { key: "z", metaKey: true })
  expect(typing.defaultPrevented).toBe(false)
  calls.undo.mockReturnValue(4)
  const words = await key(field(), { key: "z", ctrlKey: true })
  expect(words.defaultPrevented).toBe(true)
  await key(field(), { key: "z", ctrlKey: true, shiftKey: true })
  expect(calls.undo).toHaveBeenCalledTimes(2)
})

it("says where it listens, and that it does only once it does", async () => {
  const goBack = vi.fn()
  const elsewhere = { ...acts(), phase: "elsewhere" as const, title: "Totals", goBack }
  await show({ ...elsewhere, hears: false })
  expect(button("About to listen in Totals. Go back")).not.toBeNull()
  expect(host.querySelector(".desktop-listening-bars")).toBeNull()
  await show({ ...elsewhere, hears: true })
  await act(async () => button("Listening in Totals. Go back").click())
  expect(goBack).toHaveBeenCalledOnce()
})

it("cancels on Escape inside the composer, not in a menu it opened", async () => {
  const calls = acts()
  const menu = document.createElement("div")
  document.body.append(menu)
  await act(async () =>
    root.render(
      <ClockProvider now={() => 0} elapsed={() => 0}>
        <Composer
          page={false}
          text="Open"
          onTextChange={() => {}}
          model={undefined}
          models={listedModels()}
          dictation={{ ...calls, phase: "asking" }}
          companions={createPortal(<button type="button">Rename</button>, menu)}
        />
      </ClockProvider>,
    ),
  )
  const item = menu.querySelector("button")
  if (!item) throw new Error("the menu drew nothing")
  await key(item, { key: "Escape" })
  expect(calls.cancel).not.toHaveBeenCalled()
  await key(field(), { key: "Escape" })
  expect(calls.cancel).toHaveBeenCalledOnce()
  menu.remove()
})
