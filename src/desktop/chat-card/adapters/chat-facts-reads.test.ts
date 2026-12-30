import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { ChatCode } from "../model/chat-facts"
import {
  ChatFactsReads,
  restBeforeReadMs,
  type ChatFactsSource,
} from "./chat-facts-reads"

const code: ChatCode = {
  kind: "repository",
  name: "app",
  github: "o/app",
  branch: "fix",
  files: 1,
  additions: 1,
  deletions: 0,
  whole: true,
}

function reads(source: Partial<ChatFactsSource> = {}) {
  let now = 0
  const calls = {
    gatewayOf: (chat: string) => (chat.startsWith("far") ? "far" : "near"),
    code: vi.fn(source.code ?? (async () => code)),
    pull: vi.fn(source.pull ?? (async () => ({ kind: "none" }) as const)),
  }
  const held = new ChatFactsReads(calls, () => now)
  return { held, calls, pass: (ms: number) => (now += ms) }
}

const rested = () => vi.advanceTimersByTimeAsync(restBeforeReadMs)

describe("reading what a chat’s card tells", () => {
  beforeEach(() => void vi.useFakeTimers())
  afterEach(() => void vi.useRealTimers())

  it("[CHATCARD-008|unit|passing] passing over chats reads nothing", async () => {
    const { held, calls } = reads()
    for (const chat of ["a", "b", "c"]) {
      const leave = held.rest(chat)
      await vi.advanceTimersByTimeAsync(restBeforeReadMs - 1)
      leave()
    }
    await rested()
    expect(calls.code).not.toHaveBeenCalled()
  })

  it("[CHATCARD-008|unit|once] resting reads each once, and not again while fresh", async () => {
    const { held, calls, pass } = reads()
    held.rest("a")
    await rested()
    held.rest("a")
    await rested()
    expect(calls.code).toHaveBeenCalledTimes(1)
    expect(calls.pull.mock.calls).toEqual([["a", "o/app", "fix"]])
    pass(60_000)
    held.rest("a")
    await rested()
    expect(calls.code).toHaveBeenCalledTimes(2)
  })

  it("[CHATCARD-008|unit|under-way] a read under way is waited for, not repeated", async () => {
    let answer = (_: ChatCode) => {}
    const { held, calls } = reads({
      code: () => new Promise((done) => (answer = done)),
    })
    held.rest("a")
    await rested()
    held.rest("a")
    await rested()
    expect(calls.code).toHaveBeenCalledTimes(1)
    answer(code)
    await rested()
    expect(held.get("a")).toMatchObject({ code, pull: { kind: "none" }, reading: false })
  })

  it("[CHATCARD-008|unit|no-github] asks for no pull request without a GitHub branch", async () => {
    const { held, calls } = reads({ code: async () => ({ ...code, github: null }) })
    held.rest("a")
    await rested()
    expect(calls.pull).not.toHaveBeenCalled()
  })

  it("[CHATCARD-002|unit|account] another GitHub account on a gateway asks again there only", async () => {
    const { held, calls } = reads()
    for (const chat of ["a", "far"]) {
      held.rest(chat)
      await rested()
    }
    held.account("near", 7)
    held.account("near", 7)
    expect([held.get("a").pull, held.get("far").pull]).toEqual([null, { kind: "none" }])
    for (const chat of ["a", "far"]) {
      held.rest(chat)
      await rested()
    }
    expect(calls.pull.mock.calls.map(([chat]) => chat)).toEqual(["a", "far", "a"])
  })

  it("[CHATCARD-002|unit|failed-read] a failed read is told apart and tried again", async () => {
    const said = vi.spyOn(console, "error").mockImplementation(() => {})
    const { held, calls, pass } = reads({
      pull: async () => {
        throw new Error("offline")
      },
    })
    held.rest("a")
    await rested()
    expect(held.get("a")).toMatchObject({ code, pull: null, failed: true })
    pass(5_000)
    held.rest("a")
    await rested()
    expect(calls.pull).toHaveBeenCalledTimes(2)
    expect(said).toHaveBeenCalledTimes(2)
  })
})
