// @vitest-environment jsdom
import { act, createRef } from "react"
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
