import { expect, it, vi } from "vitest"
import {
  createKeptPages,
  type KeepAnswer,
  type KeptPage,
  type KeptPagesSource,
} from "./kept-pages"

const tempo: KeptPage = {
  artifactId: "tempo",
  version: 1,
  title: "Tempo",
  digest: "one",
  size: 1,
}
const settled = () => new Promise<void>((resolve) => setTimeout(resolve))

function gateway() {
  let show: (pages: readonly KeptPage[]) => void = () => undefined
  const answers: ((answer: KeepAnswer) => void)[] = []
  const stop = vi.fn()
  const asked = () => new Promise<KeepAnswer>((resolve) => answers.push(resolve))
  const source = {
    follow: vi.fn((heard: typeof show) => {
      show = heard
      return stop
    }),
    add: vi.fn(asked),
    remove: vi.fn(asked),
  } satisfies KeptPagesSource
  return {
    source,
    stop,
    tells: (...pages: KeptPage[]) => show(pages),
    answers: async (answer: KeepAnswer) => {
      answers.shift()?.(answer)
      await settled()
    },
  }
}

it("shows only the list it was told last, whatever its own asks are answered (CHATVIEW-026)", async () => {
  const { source, tells, answers } = gateway()
  const kept = createKeptPages(source)
  kept.subscribe(() => undefined)
  kept.keep(tempo)
  await answers("done")
  expect(kept.now().pages).toEqual([])
  expect(kept.now().asking.size).toBe(0)
  tells(tempo)
  expect(kept.now().pages).toEqual([tempo])
  kept.drop("tempo")
  await answers("done")
  expect(kept.now().pages).toEqual([tempo])
  tells()
  expect(kept.now().pages).toEqual([])
})

it("asks once at a time for a page, and says why one was refused until the list moves (CHATVIEW-027)", async () => {
  const { source, tells, answers } = gateway()
  const kept = createKeptPages(source)
  kept.subscribe(() => undefined)
  kept.keep(tempo)
  kept.keep(tempo)
  expect(source.add).toHaveBeenCalledTimes(1)
  expect(kept.now().asking.has("tempo")).toBe(true)
  await answers("full")
  expect(kept.now().refused.get("tempo")).toEqual({ ask: "keep", why: "full" })
  kept.keep(tempo)
  expect(kept.now().refused.size).toBe(0)
  await answers("full")
  tells()
  expect(kept.now().refused.size).toBe(0)
})

it("a source that throws is a refusal, not a wait that never ends (CHATVIEW-027)", async () => {
  const { source } = gateway()
  source.add.mockRejectedValue(new Error("lost"))
  const kept = createKeptPages(source)
  kept.keep(tempo)
  await settled()
  expect(kept.now().refused.get("tempo")).toEqual({ ask: "keep", why: "failed" })
  expect(kept.now().asking.size).toBe(0)
})

it("follows once for everyone who watches, and stops with the last (CHATVIEW-026)", () => {
  const { source, stop } = gateway()
  const kept = createKeptPages(source)
  const leaves = [kept.subscribe(() => undefined), kept.subscribe(() => undefined)]
  expect(source.follow).toHaveBeenCalledTimes(1)
  leaves[0]?.()
  expect(stop).not.toHaveBeenCalled()
  leaves[1]?.()
  expect(stop).toHaveBeenCalledTimes(1)
  kept.subscribe(() => undefined)
  expect(source.follow).toHaveBeenCalledTimes(2)
})
