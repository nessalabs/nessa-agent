// @vitest-environment jsdom
import { act, createRef, type Ref } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, expect, it } from "vitest"
import { AddressBar, type AddressControls } from "./address-bar"

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
})

it("selects the whole address again on a second ⌘L after the address was edited", async () => {
  const controls = createRef<AddressControls>()
  const url = "https://example.com/page"
  await act(async () =>
    root.render(
      <AddressBar
        url={url}
        title="Example"
        favicon={null}
        template="https://search.example/?q=%s"
        engine="Search"
        placeholder="Search or enter address"
        controlRef={controls}
        find={async () => []}
        onGo={() => {}}
      />,
    ),
  )
  await act(async () => controls.current?.edit())
  const field = host.querySelector("input")
  if (!field) throw new Error("no address field")
  expect(document.activeElement).toBe(field)
  await act(async () => {
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      field,
      "https://exa",
    )
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
  field.setSelectionRange(field.value.length, field.value.length)
  await act(async () => controls.current?.edit())
  expect(document.activeElement).toBe(field)
  expect(field.value).toBe(url)
  expect([field.selectionStart, field.selectionEnd]).toEqual([0, url.length])
})

const bar = (url: string, controlRef: Ref<AddressControls>) => (
  <AddressBar
    url={url}
    title={null}
    favicon={null}
    template="https://search.example/?q=%s"
    engine="Search"
    placeholder="Search or enter address"
    controlRef={controlRef}
    find={async () => []}
    onGo={() => {}}
  />
)

it("shows and selects the page's address when it arrives in an untouched field", async () => {
  const controls = createRef<AddressControls>()
  const url = "https://example.com/page"
  await act(async () => root.render(bar("", controls)))
  await act(async () => controls.current?.edit())
  const field = host.querySelector("input")
  if (!field) throw new Error("no address field")
  expect(field.value).toBe("")
  await act(async () => root.render(bar(url, controls)))
  expect(field.value).toBe(url)
  expect([field.selectionStart, field.selectionEnd]).toEqual([0, url.length])
})

it.each(["exa", ""])(
  "keeps what was typed (%j) when the page's address changes",
  async (typed) => {
    const controls = createRef<AddressControls>()
    await act(async () => root.render(bar("https://example.com/old", controls)))
    await act(async () => controls.current?.edit())
    const field = host.querySelector("input")
    if (!field) throw new Error("no address field")
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
        field,
        typed,
      )
      field.dispatchEvent(new Event("input", { bubbles: true }))
    })
    await act(async () => root.render(bar("https://example.com/new", controls)))
    expect(field.value).toBe(typed)
    expect(field.selectionStart).toBe(typed.length)
    expect(field.selectionEnd).toBe(typed.length)
  },
)

it("keeps the address and the caret once the caret was placed", async () => {
  const controls = createRef<AddressControls>()
  const url = "https://example.com/old"
  await act(async () => root.render(bar(url, controls)))
  await act(async () => controls.current?.edit())
  const field = host.querySelector("input")
  if (!field) throw new Error("no address field")
  await act(async () => {
    field.setSelectionRange(url.length, url.length)
    field.dispatchEvent(new KeyboardEvent("keyup", { key: "End", bubbles: true }))
  })
  await act(async () => root.render(bar("https://example.com/new", controls)))
  expect(field.value).toBe(url)
  expect([field.selectionStart, field.selectionEnd]).toEqual([url.length, url.length])
})

it("opens with the address that arrived while it was closed", async () => {
  const controls = createRef<AddressControls>()
  const url = "https://example.com/new"
  await act(async () => root.render(bar("https://example.com/old", controls)))
  await act(async () => root.render(bar(url, controls)))
  await act(async () => controls.current?.edit())
  const field = host.querySelector("input")
  expect(field?.value).toBe(url)
  expect([field?.selectionStart, field?.selectionEnd]).toEqual([0, url.length])
})
