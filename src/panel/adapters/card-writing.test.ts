// @vitest-environment jsdom
import { afterEach, expect, it, vi } from "vitest"

import type { AppStore } from "../../store"
import { cardWriting, type WrittenBlock } from "./card-writing"

const text = (words: string) => ({ kind: "text", text: words })
const tool = { kind: "tool", text: "" }
const answer = (status: string, ...parts: object[]) => ({
  from: "assistant",
  turnId: "turn",
  status,
  parts,
})
const asked = { from: "user", turnId: "turn" }

function bench(turns: object[] = []) {
  let now = turns
  const told = new Set<() => void>()
  const store = {
    getState: () => ({ conversation: { conversations: [{ turns: now }] } }),
    subscribe: (listener: () => void) => {
      told.add(listener)
      return () => told.delete(listener)
    },
  } as unknown as AppStore
  return {
    told,
    writing: cardWriting(store, {
      setTimeout: (run, ms) => setTimeout(run, ms),
      clearTimeout: (timer) => clearTimeout(timer as never),
    }),
    becomes(...next: object[]) {
      now = next
      for (const listener of told) listener()
    },
  }
}

afterEach(() => void vi.useRealTimers())

it("[ONSCREEN-040|test|each-line-once] hands on a block as it grows, and the ones before it as they ended", () => {
  const { writing, becomes } = bench()
  const wrote: [string, string, boolean][] = []
  const turns = ["turn"]
  writing.follow({
    turns: () => turns,
    wrote: (_, { id, written, isOver }: WrittenBlock) =>
      wrote.push([id, written.say, isOver]),
  })
  const first = "Look.\n```screen\nsay One"
  becomes(asked, answer("running", text(first)))
  const same = answer("running", text(`${first} two.\n\`\`\`\n`), tool)
  becomes(asked, same)
  becomes(asked, same)
  becomes(asked, answer("running", ...same.parts, text("```screen\nsay Three.\n")))
  turns.length = 0
  becomes(asked, answer("completed", text("```screen\nsay Four.\n```")))
  expect(wrote).toEqual([
    ["turn:0", "", false],
    ["turn:0", "One two.", true],
    ["turn:1", "Three.", false],
  ])
})

it("[ONSCREEN-041|test|cut-off] a block the agent never closed is over when the turn is completed, and cut off when it is stopped", () => {
  const { writing, becomes } = bench()
  const wrote = vi.fn()
  writing.follow({ turns: () => ["turn"], wrote })
  for (const [status, isOver, say] of [
    ["cancelled", false, "One"],
    ["completed", true, "One two"],
  ] as const) {
    becomes(asked, answer(status, text("```screen\nsay One two")))
    const written = expect.objectContaining({ say })
    expect(wrote).toHaveBeenLastCalledWith("turn", { id: "turn:0", isOver, written })
  }
})

it("[ONSCREEN-041|test|catches-up] knows when the chat has all of a turn, and doesn't wait for it long", async () => {
  vi.useFakeTimers()
  const { writing, becomes, told } = bench([asked])
  const done = vi.fn()
  await writing.caughtUp("other")
  void writing.caughtUp("turn").then(done)
  becomes(asked, answer("running", text("One")))
  await vi.advanceTimersByTimeAsync(1_000)
  expect(done).not.toHaveBeenCalled()
  becomes(asked, answer("completed", text("One")))
  await vi.advanceTimersByTimeAsync(0)
  expect(done).toHaveBeenCalledOnce()
  becomes(asked)
  void writing.caughtUp("turn").then(done)
  await vi.advanceTimersByTimeAsync(2_000)
  expect(done).toHaveBeenCalledTimes(2)
  expect(told.size).toBe(0)
})
