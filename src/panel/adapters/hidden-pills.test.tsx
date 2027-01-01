// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { afterEach, expect, it, vi } from "vitest"
import { useHiddenPills } from "./hidden-pills"

let hidden: readonly string[]
let hide: (mark: string) => void

function Pills() {
  ;[hidden, hide] = useHiddenPills()
  return null
}

async function openPanel() {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const root = createRoot(document.createElement("div"))
  await act(async () => root.render(<Pills />))
  return () => act(async () => root.unmount())
}

afterEach(() => {
  window.localStorage.clear()
  vi.restoreAllMocks()
})

it("[CHATVIEW-046|test|stays-hidden] a hidden pill stays hidden when Nessa is opened again", async () => {
  const quit = await openPanel()
  await act(async () => hide("card 1.0"))
  expect(hidden).toEqual(["card 1.0"])
  await quit()
  const quitAgain = await openPanel()
  expect(hidden).toEqual(["card 1.0"])
  await quitAgain()
})

it("[CHATVIEW-046|test|stays-hidden] storage that can't be read or written hides the pill until then", async () => {
  window.localStorage.setItem("nessa.pills.hidden", "{")
  const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("full")
  })
  const quit = await openPanel()
  expect(hidden).toEqual([])
  await act(async () => hide("card 1.0"))
  expect(hidden).toEqual(["card 1.0"])
  expect(warned).toHaveBeenCalled()
  await quit()
})
