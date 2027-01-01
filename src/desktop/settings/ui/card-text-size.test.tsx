// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { CardTextSize } from "./card-text-size"

const { readCardTextSize, setCardTextSize } = vi.hoisted(() => ({
  readCardTextSize: vi.fn<() => Promise<number | null>>(),
  setCardTextSize: vi.fn<(size: number) => Promise<void>>(),
}))
vi.mock("../../../host", async (original) => ({
  ...(await original<typeof import("../../../host")>()),
  readCardTextSize,
  setCardTextSize,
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
  await act(async () => root.render(<CardTextSize />))
}

const slider = () => box.querySelector<HTMLInputElement>("input[type=range]")
const move = (to: number) =>
  act(async () => {
    const input = slider()
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      `${to}`,
    )
    input?.dispatchEvent(new Event("input", { bubbles: true }))
  })

it("[ONSCREEN-046|test|no-slider-without-cards] shows nothing where there are no cards", async () => {
  readCardTextSize.mockResolvedValue(null)
  await show()
  expect(box.textContent).toBe("")
})

it("[ONSCREEN-046|test|slider] shows the size by name, saves another one, and goes back when it is not saved", async () => {
  readCardTextSize.mockResolvedValue(14)
  setCardTextSize.mockResolvedValueOnce().mockRejectedValueOnce(new Error("no room"))
  await show()
  expect(slider()?.getAttribute("aria-valuetext")).toBe("Standard")
  await move(3)
  expect(setCardTextSize).toHaveBeenLastCalledWith(19)
  expect(box.textContent).toContain("Larger")
  await move(5)
  expect(setCardTextSize).toHaveBeenLastCalledWith(28)
  expect(slider()?.getAttribute("aria-valuetext")).toBe("Larger")
})

it("[ONSCREEN-046|test|last-choice-stays] a choice that failed doesn't take a later one back, and a page opened again waits for it", async () => {
  let fail = () => {}
  let size = 14
  readCardTextSize.mockImplementation(async () => size)
  setCardTextSize.mockReturnValueOnce(
    new Promise((_, reject) => (fail = () => reject(new Error("no room")))),
  )
  setCardTextSize.mockImplementation(async (next) => void (size = next))
  await show()
  for (const step of [2, 3, 2]) await move(step)
  act(() => unmount())
  await show()
  expect(slider()).toBeNull()
  await act(async () => fail())
  expect(slider()?.getAttribute("aria-valuetext")).toBe("Large")

  setCardTextSize.mockReturnValueOnce(
    new Promise((_, reject) => (fail = () => reject(new Error("no room")))),
  )
  for (const step of [3, 4, 3]) await move(step)
  await act(async () => fail())
  expect(slider()?.getAttribute("aria-valuetext")).toBe("Larger")
})
