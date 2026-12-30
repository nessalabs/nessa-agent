import { describe, expect, it, vi } from "vitest"
import type { DictationSnapshot } from "../../dictation/application/dictation-controller"
import type { DictationDrafts } from "../../dictation/application/ports"
import {
  nothingHeard,
  type DictationProblem,
  type SpeechModelState,
} from "../../dictation/model/dictation"
import { AskBar, NOTICE_MS } from "./ask-bar"

function bench(model: SpeechModelState | null = { kind: "ready" }) {
  vi.useFakeTimers()
  let snapshot: DictationSnapshot = {
    phase: "idle",
    sessionId: null,
    heard: nothingHeard,
    startedAt: 0,
    model,
  }
  let drafts!: DictationDrafts
  let tell!: (notice: unknown, problem: DictationProblem) => void
  let told = () => {}
  const change = (next: Partial<DictationSnapshot>) => {
    snapshot = { ...snapshot, ...next }
    told()
  }
  const said: [number, string][] = []
  const host = {
    said: vi.fn(async (id: number, words: string) => said.push([id, words]) > 0),
    barDone: vi.fn(async () => {}),
  }
  const getModel = vi.fn(async () => ({ order: 1, state: { kind: "ready" } as const }))
  const dictation = {
    snapshot: () => snapshot,
    subscribe: (listener: () => void) => {
      told = listener
      return () => {}
    },
    level: () => 0,
    press: vi.fn(() => change({ phase: "asking" })),
    done: vi.fn(() => change({ phase: "finishing" })),
    cancel: vi.fn(() => {
      const wasSpeaking = drafts.speaking()
      change({ phase: "idle", heard: nothingHeard })
      if (wasSpeaking !== null) drafts.cancel(wasSpeaking, "")
    }),
  }
  const bar = new AskBar({
    host,
    speech: { getModel },
    timers: {
      now: () => Date.now(),
      setTimeout,
      clearTimeout: (h) => clearTimeout(h as never),
    },
    dictation: (given, failed) => {
      drafts = given
      tell = failed
      return dictation
    },
  })
  return {
    bar,
    host,
    said,
    dictation,
    getModel,
    change,
    listens: () => {
      expect(drafts.begin("ask", { at: 0, revision: null })).toBe(true)
      change({ phase: "listening" })
    },
    ends: (words: string) => {
      change({ phase: "idle" })
      drafts.end("ask", words)
    },
    fails: (problem: DictationProblem) => tell({}, problem),
  }
}

describe("spec: the bar shown while the keys are held", () => {
  it("HOLDASK-002 HOLDASK-003 says the words once after letting go, and leaves", async () => {
    const { bar, host, said, listens, ends, dictation } = bench()
    bar.hold({ phase: "held", id: 1, seen: true })
    expect(dictation.press).toHaveBeenCalledOnce()
    listens()
    bar.hold({ phase: "let-go", id: 1 })
    expect(dictation.done).toHaveBeenCalledOnce()
    expect(bar.snapshot().kind).toBe("hearing")
    ends("Is this right?")
    expect(said).toEqual([[1, "Is this right?"]])
    expect(bar.snapshot()).toEqual({ kind: "gone" })
    expect(host.barDone).not.toHaveBeenCalled()
    await vi.advanceTimersByTimeAsync(0)
    expect(host.barDone).toHaveBeenCalledOnce()
  })

  it("HOLDASK-003 tells the person when nothing was heard", () => {
    const { bar, said, listens, ends } = bench()
    bar.hold({ phase: "held", id: 1, seen: true })
    listens()
    bar.hold({ phase: "let-go", id: 1 })
    ends("  ")
    expect(said).toEqual([[1, "  "]])
    expect(bar.snapshot()).toMatchObject({ kind: "notice" })
    vi.advanceTimersByTime(NOTICE_MS)
    expect(bar.snapshot()).toEqual({ kind: "gone" })
  })

  it("HOLDASK-003 frees the keys when they are let go before it listens", () => {
    const { bar, said, dictation } = bench()
    bar.hold({ phase: "held", id: 1, seen: true })
    bar.hold({ phase: "let-go", id: 1 })
    expect(dictation.cancel).toHaveBeenCalledOnce()
    expect(said).toEqual([[1, ""]])
    expect(bar.snapshot()).toEqual({ kind: "gone" })
  })

  it("HOLDASK-001 sends nothing after another key", () => {
    const { bar, said, listens } = bench()
    bar.hold({ phase: "held", id: 1, seen: true })
    listens()
    bar.hold({ phase: "cancelled", id: 1 })
    expect(said).toEqual([])
    expect(bar.snapshot()).toEqual({ kind: "gone" })
  })

  it("keeps the bar for a new hold that starts while it is leaving", async () => {
    const { bar, host, listens, ends } = bench()
    bar.hold({ phase: "held", id: 1, seen: true })
    listens()
    bar.hold({ phase: "let-go", id: 1 })
    ends("one")
    bar.hold({ phase: "held", id: 2, seen: true })
    await vi.advanceTimersByTimeAsync(0)
    expect(bar.snapshot().kind).toBe("hearing")
    expect(host.barDone).not.toHaveBeenCalled()
  })

  it("HOLDASK-007 gets speech ready first and listens if the keys are still held", () => {
    const { bar, change, dictation, getModel } = bench({ kind: "missing", problem: null })
    bar.hold({ phase: "held", id: 1, seen: true })
    expect(getModel).toHaveBeenCalledOnce()
    change({ model: { kind: "getting", received: 25, total: 100 } })
    expect(bar.snapshot()).toEqual({ kind: "getting", progress: 0.25 })
    change({ model: { kind: "ready" } })
    expect(dictation.press).toHaveBeenCalledOnce()
  })

  it("HOLDASK-007 goes on getting speech ready after the keys are let go", () => {
    const { bar, change, said, dictation } = bench({ kind: "missing", problem: null })
    bar.hold({ phase: "held", id: 1, seen: true })
    bar.hold({ phase: "let-go", id: 1 })
    expect(said).toEqual([[1, ""]])
    change({ model: { kind: "getting", received: 50, total: 100 } })
    expect(bar.snapshot()).toEqual({ kind: "getting", progress: 0.5 })
    change({ model: { kind: "ready" } })
    expect(dictation.press).not.toHaveBeenCalled()
    expect(bar.snapshot()).toMatchObject({ kind: "notice", notice: { title: "Ready" } })
  })

  it("waits for word about the speech model before it does anything", () => {
    const { bar, change, dictation, getModel } = bench(null)
    bar.hold({ phase: "held", id: 1, seen: true })
    expect(getModel).not.toHaveBeenCalled()
    change({ model: { kind: "ready" } })
    expect(dictation.press).toHaveBeenCalledOnce()
  })

  it("HOLDASK-005 says why it can't listen, and frees the keys", () => {
    const { bar, said, change, fails } = bench()
    bar.hold({ phase: "held", id: 1, seen: true })
    change({ phase: "idle" })
    fails("microphone-refused")
    expect(said).toEqual([[1, ""]])
    expect(bar.snapshot()).toMatchObject({
      kind: "notice",
      notice: { title: "Nessa Panel can’t use the microphone" },
    })
  })

  it("HOLDASK-005 sends the words so far when the microphone stops", () => {
    const { bar, said, listens, ends, fails } = bench()
    bar.hold({ phase: "held", id: 1, seen: true })
    listens()
    ends("so far")
    fails("microphone-stopped")
    expect(said).toEqual([[1, "so far"]])
    expect(bar.snapshot()).toMatchObject({
      notice: { body: "What you said so far was sent." },
    })
  })

  it("HOLDASK-005 doesn’t say it sent something when nothing was heard", () => {
    const { bar, listens, ends, fails } = bench()
    bar.hold({ phase: "held", id: 1, seen: true })
    listens()
    ends("")
    fails("microphone-stopped")
    expect(bar.snapshot()).toMatchObject({ notice: { body: "Hold the keys again." } })
  })

  it("HOLDASK-005 says so when the words came too late to be sent", async () => {
    const { bar, host, listens, ends } = bench()
    host.said.mockResolvedValue(false)
    bar.hold({ phase: "held", id: 1, seen: true })
    listens()
    bar.hold({ phase: "let-go", id: 1 })
    ends("far too late")
    await vi.advanceTimersByTimeAsync(0)
    expect(bar.snapshot()).toMatchObject({
      notice: { title: "Nessa couldn’t send that" },
    })
    expect(host.barDone).not.toHaveBeenCalled()
  })

  it("asks for the microphone once in a hold, also when it is refused", () => {
    const { bar, change, dictation, fails } = bench()
    bar.hold({ phase: "held", id: 1, seen: true })
    change({ phase: "idle" })
    expect(dictation.press).toHaveBeenCalledOnce()
    fails("microphone-refused")
    bar.hold({ phase: "let-go", id: 1 })
    bar.hold({ phase: "held", id: 2, seen: true })
    expect(dictation.press).toHaveBeenCalledTimes(2)
  })
})
