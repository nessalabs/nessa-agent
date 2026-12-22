// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, describe, expect, it, vi } from "vitest"
import { ChoiceMenu } from "./choice-menu"

const options = [
  { id: "one", label: "One" },
  { id: "two", label: "Two" },
] as const

afterEach(() => vi.unstubAllGlobals())

describe("a choice menu that rests", () => {
  it("opens nothing while busy, and does not open by itself afterwards", async () => {
    vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
    const host = document.body.appendChild(document.createElement("div"))
    const root = createRoot(host)
    const draw = (busy: boolean) =>
      act(async () =>
        root.render(
          <ChoiceMenu
            label="Pick"
            value="one"
            options={options}
            busy={busy}
            onChange={() => {}}
          />,
        ),
      )
    const enter = () =>
      act(async () => {
        host
          .querySelector("[data-choice-trigger]")
          ?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
      })
    const menu = () => document.querySelector('[role="menu"]')
    await draw(true)
    await enter()
    expect(menu()).toBeNull()
    await draw(false)
    expect(menu()).toBeNull()
    await enter()
    expect(menu()).not.toBeNull()
    await draw(true)
    await draw(false)
    expect(menu()).toBeNull()
    act(() => root.unmount())
    host.remove()
  })
})
