// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"
import { useHiddenPills, type PillStorage } from "./hidden-pills"

let hidden: readonly string[]
let hide: (mark: string) => void

function Pills({ storage }: { storage: PillStorage }) {
  ;[hidden, hide] = useHiddenPills(storage)
  return null
}

async function openPanel(storage: PillStorage) {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const root = createRoot(document.createElement("div"))
  await act(async () => root.render(<Pills storage={storage} />))
  return () => act(async () => root.unmount())
}

it("[CHATVIEW-046|test|stays-hidden] a hidden pill stays hidden when Nessa is opened again", async () => {
  const kept = new Map<string, string>()
  const storage = {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
  }
  const quit = await openPanel(storage)
  await act(async () => hide("card 1.0"))
  expect(hidden).toEqual(["card 1.0"])
  await quit()
  const quitAgain = await openPanel(storage)
  expect(hidden).toEqual(["card 1.0"])
  await quitAgain()
})

it("[CHATVIEW-046|test|stays-hidden] storage that can't be read or written hides the pill until then", async () => {
  const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
  const quit = await openPanel({
    getItem: () => "{",
    setItem: () => {
      throw new Error("full")
    },
  })
  expect(hidden).toEqual([])
  await act(async () => hide("card 1.0"))
  expect(hidden).toEqual(["card 1.0"])
  expect(warned).toHaveBeenCalled()
  warned.mockRestore()
  await quit()
})
