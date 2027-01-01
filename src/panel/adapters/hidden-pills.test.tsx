// @vitest-environment jsdom
import { act } from "react"
import { createRoot } from "react-dom/client"
import { expect, it, vi } from "vitest"
import { useHiddenPills, type OpenPillStorage } from "./hidden-pills"

let hidden: readonly string[]
let hide: (mark: string) => void

function Pills({ open }: { open: OpenPillStorage }) {
  ;[hidden, hide] = useHiddenPills(open)
  return null
}

async function openPanel(open: OpenPillStorage) {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  const root = createRoot(document.createElement("div"))
  await act(async () => root.render(<Pills open={open} />))
  return () => act(async () => root.unmount())
}

it("[CHATVIEW-046|test|stays-hidden] a hidden pill stays hidden when Nessa is opened again", async () => {
  const kept = new Map<string, string>()
  const storage = {
    getItem: (key: string) => kept.get(key) ?? null,
    setItem: (key: string, value: string) => void kept.set(key, value),
  }
  const quit = await openPanel(() => storage)
  await act(async () => hide("card 1.0"))
  expect(hidden).toEqual(["card 1.0"])
  await quit()
  const quitAgain = await openPanel(() => storage)
  expect(hidden).toEqual(["card 1.0"])
  await quitAgain()
})

const broken: [string, OpenPillStorage][] = [
  [
    "is refused",
    () => {
      throw new Error("denied")
    },
  ],
  [
    "can't be read or written",
    () => ({
      getItem: () => "{",
      setItem: () => {
        throw new Error("full")
      },
    }),
  ],
]

it.each(broken)(
  "[CHATVIEW-046|test|stays-hidden] storage that %s hides the pill until then",
  async (_, open) => {
    const warned = vi.spyOn(console, "warn").mockImplementation(() => {})
    const quit = await openPanel(open)
    expect(hidden).toEqual([])
    await act(async () => hide("card 1.0"))
    expect(hidden).toEqual(["card 1.0"])
    expect(warned).toHaveBeenCalled()
    warned.mockRestore()
    await quit()
  },
)
