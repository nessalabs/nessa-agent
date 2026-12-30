// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { AskKeysRow } from "./ask-keys-row"

const { readAskKeys, setAskKeys } = vi.hoisted(() => ({
  readAskKeys: vi.fn<() => Promise<string | null>>(),
  setAskKeys: vi.fn<(keys: string) => Promise<void>>(),
}))
vi.mock("../../../host", async (original) => ({
  ...(await original<typeof import("../../../host")>()),
  readAskKeys,
  setAskKeys,
}))

let box: HTMLDivElement
let unmount: () => void
beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  box = document.body.appendChild(document.createElement("div"))
})
afterEach(() => {
  act(() => unmount())
  box.remove()
  vi.unstubAllGlobals()
})
const show = async () => {
  const root = createRoot(box)
  unmount = () => root.unmount()
  await act(async () => root.render(<AskKeysRow />))
}

it("HOLDASK-006 shows no choice where the keys can't be held", async () => {
  readAskKeys.mockResolvedValue(null)
  await show()
  expect(box.textContent).toBe("")
})

it("HOLDASK-006 shows the chosen keys, and goes back when a change is not saved", async () => {
  readAskKeys.mockResolvedValue("option-command")
  setAskKeys.mockRejectedValue(new Error("no room"))
  await show()
  expect(box.textContent).toContain("⌥ Option + ⌘ Command")
  const trigger = box.querySelector("button")
  await act(async () => {
    trigger?.focus()
    trigger?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    trigger?.click()
  })
  const off = [
    ...document.querySelectorAll<HTMLElement>('[role="menuitemradio"], [role="option"]'),
  ].find((each) => each.textContent?.includes("Off"))
  expect(off).toBeDefined()
  await act(async () => off?.click())
  expect(setAskKeys).toHaveBeenCalledWith("off")
  expect(box.textContent).toContain("⌥ Option + ⌘ Command")
})
