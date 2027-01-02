import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { stillReader, type AskedStill, type ReadStill } from "./still-reader"

const bytes = new Uint8Array([1])
const picture = () => ({ close: vi.fn() }) as unknown as ImageBitmap
const here = picture()

function worker() {
  const asked: AskedStill[] = []
  const made = {
    onmessage: undefined as ((event: { data: ReadStill }) => void) | undefined,
    onerror: undefined as (() => void) | undefined,
    postMessage: (ask: AskedStill) => void asked.push(ask),
    terminate: vi.fn(),
  }
  return { asked, made, open: () => made as unknown as Worker }
}

beforeEach(
  () =>
    void vi.stubGlobal(
      "createImageBitmap",
      vi.fn(async () => here),
    ),
)
afterEach(() => void vi.unstubAllGlobals())

it("[SIMVIEW-027|test|aside] reads a still picture away from the page", async () => {
  const { asked, made, open } = worker()
  const reader = stillReader(open)
  const [first, second] = [reader.read(bytes), reader.read(bytes)]
  const [one, two] = [picture(), picture()]
  expect(asked.map(({ number }) => number)).toEqual([1, 2])
  made.onmessage?.({ data: { number: 2, picture: two } })
  made.onmessage?.({ data: { number: 1, picture: one } })
  expect(await first).toBe(one)
  expect(await second).toBe(two)
  expect(createImageBitmap).not.toHaveBeenCalled()
})

it("[SIMVIEW-027|test|here] reads it on the page when it can't be read away from it", async () => {
  const { made, open } = worker()
  const reader = stillReader(open)
  const waiting = reader.read(bytes)
  made.onerror?.()
  expect(await waiting).toBe(here)
  expect(await reader.read(bytes)).toBe(here)
  expect(made.terminate).toHaveBeenCalledOnce()

  const without = stillReader(() => {
    throw new Error("no workers")
  })
  expect(await without.read(bytes)).toBe(here)
})

it("[SIMVIEW-027|test|closed] reads nothing more once the picture is closed", async () => {
  const { made, open } = worker()
  const reader = stillReader(open)
  const waiting = reader.read(bytes)
  reader.close()
  const late = picture()
  made.onmessage?.({ data: { number: 1, picture: late } })
  expect(await waiting).toBeUndefined()
  expect(late.close).toHaveBeenCalledOnce()
  expect(made.terminate).toHaveBeenCalledOnce()
  expect(createImageBitmap).not.toHaveBeenCalled()
})
