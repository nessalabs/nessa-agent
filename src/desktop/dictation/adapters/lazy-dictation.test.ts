import { describe, expect, it, vi } from "vitest"
import type { DictationSnapshot } from "../../../dictation/application/dictation-controller"
import { nothingHeard, type ToldModel } from "../../../dictation/model/dictation"
import { lazyDictation } from "./lazy-dictation"

function fakeController() {
  const listeners = new Set<() => void>()
  let snapshot: DictationSnapshot = {
    phase: "idle",
    sessionId: null,
    heard: nothingHeard,
    startedAt: 0,
    model: null,
  }
  const shown: string[] = []
  const unshown: string[] = []
  const presses: Array<{ sessionId: string; at: number }> = []
  return {
    presses,
    shown,
    unshown,
    emit(next: DictationSnapshot) {
      snapshot = next
      for (const listener of [...listeners]) listener()
    },
    controller: {
      snapshot: () => snapshot,
      subscribe: (listener: () => void) => {
        listeners.add(listener)
        return () => listeners.delete(listener)
      },
      level: () => 0.5,
      press: vi.fn((sessionId: string, at: number) => {
        presses.push({ sessionId, at })
        snapshot = {
          phase: "asking",
          sessionId,
          heard: nothingHeard,
          startedAt: 100,
          model: { kind: "ready" },
        }
        for (const listener of [...listeners]) listener()
      }),
      done: vi.fn(),
      cancel: vi.fn(),
      show: vi.fn((sessionId: string) => {
        shown.push(sessionId)
        return () => {
          unshown.push(sessionId)
        }
      }),
      leave: vi.fn(),
    },
  }
}

describe("lazyDictation", () => {
  it("[UIBUNDLE-003|unit|dictation-lazy-loads-on-first-press] stays idle before press and loads the controller on first press", async () => {
    const fake = fakeController()
    const load = vi.fn(async () => fake.controller)
    const dictation = lazyDictation({ load })

    expect(dictation.snapshot().phase).toBe("idle")
    expect(dictation.level()).toBe(0)
    expect(load).not.toHaveBeenCalled()

    const release = dictation.show("chat-1")
    const listener = vi.fn()
    const unsubscribe = dictation.subscribe(listener)

    dictation.press("chat-1", 4)
    expect(load).toHaveBeenCalledTimes(1)
    await vi.waitFor(() => expect(fake.presses).toEqual([{ sessionId: "chat-1", at: 4 }]))

    expect(fake.shown).toEqual(["chat-1"])
    expect(dictation.snapshot().phase).toBe("asking")
    expect(dictation.level()).toBe(0.5)
    expect(listener).toHaveBeenCalled()

    release()
    expect(fake.unshown).toEqual(["chat-1"])
    unsubscribe()
  })

  it("aborts a queued press if cancelled or left while the module is still loading", async () => {
    const fake = fakeController()
    let resolveLoad!: (controller: typeof fake.controller) => void
    const load = vi.fn(
      () =>
        new Promise<typeof fake.controller>((resolve) => {
          resolveLoad = resolve
        }),
    )
    const dictation = lazyDictation({ load })

    const listener = vi.fn()
    dictation.subscribe(listener)

    dictation.press("chat-1", 2)
    expect(dictation.snapshot().phase).toBe("asking")
    expect(dictation.snapshot().sessionId).toBe("chat-1")
    expect(listener).toHaveBeenCalledTimes(1)

    dictation.cancel()
    expect(dictation.snapshot().phase).toBe("idle")
    expect(dictation.snapshot().sessionId).toBeNull()
    expect(listener).toHaveBeenCalledTimes(2)

    resolveLoad(fake.controller)
    await Promise.resolve()
    await Promise.resolve()

    expect(fake.controller.press).not.toHaveBeenCalled()
  })

  it("reports load failure via tell and allows a subsequent retry", async () => {
    const fake = fakeController()
    const tell = vi.fn()
    const load = vi
      .fn<() => Promise<typeof fake.controller>>()
      .mockRejectedValueOnce(new Error("boom"))
      .mockResolvedValueOnce(fake.controller)
    const errorSpy = vi.spyOn(console, "error").mockImplementation(() => {})
    try {
      const dictation = lazyDictation({ load, tell })
      dictation.press("chat-1", 0)
      await vi.waitFor(() => expect(tell).toHaveBeenCalledTimes(1))

      dictation.press("chat-1", 3)
      await vi.waitFor(() =>
        expect(fake.presses).toEqual([{ sessionId: "chat-1", at: 3 }]),
      )
    } finally {
      errorSpy.mockRestore()
    }
  })

  it("cancels a queued press when its last visible composer unmounts while loading, but keeps it when another stays mounted", async () => {
    const fake = fakeController()
    let resolveLoad!: (controller: typeof fake.controller) => void
    const load = vi.fn(
      () =>
        new Promise<typeof fake.controller>((resolve) => {
          resolveLoad = resolve
        }),
    )
    const dictation = lazyDictation({ load })

    const first = dictation.show("chat-1")
    const second = dictation.show("chat-1")
    dictation.press("chat-1", 2)
    first()
    second()
    resolveLoad(fake.controller)
    await Promise.resolve()
    await Promise.resolve()

    expect(fake.controller.press).not.toHaveBeenCalled()
  })

  it("keeps a queued press when one of two composers for the same session unmounts while loading", async () => {
    const fake = fakeController()
    let resolveLoad!: (controller: typeof fake.controller) => void
    const load = vi.fn(
      () =>
        new Promise<typeof fake.controller>((resolve) => {
          resolveLoad = resolve
        }),
    )
    const dictation = lazyDictation({ load })

    const first = dictation.show("chat-1")
    const second = dictation.show("chat-1")
    dictation.press("chat-1", 2)
    first()
    resolveLoad(fake.controller)
    await vi.waitFor(() => expect(fake.presses).toEqual([{ sessionId: "chat-1", at: 2 }]))
    second()
  })

  it("[DICTATE-005|unit|only-with-the-model] follows the speech model before the first press", async () => {
    let tell: (told: ToldModel) => void = () => {}
    const stop = vi.fn()
    let read: (told: ToldModel) => void = () => {}
    const fake = fakeController()
    const dictation = lazyDictation({
      load: async () => fake.controller,
      speech: {
        readModel: () => new Promise((resolve) => (read = resolve)),
        onModel: (handler) => {
          tell = handler
          return stop
        },
      },
    })
    tell({ order: 2, state: { kind: "missing", problem: null } })
    expect(dictation.snapshot().model?.kind).toBe("missing")
    read({ order: 1, state: { kind: "ready" } })
    await Promise.resolve()
    expect(dictation.snapshot().model?.kind).toBe("missing")
    tell({ order: 3, state: { kind: "ready" } })
    expect(dictation.snapshot().model?.kind).toBe("ready")
    dictation.press("chat-1", 0)
    await vi.waitFor(() => expect(stop).toHaveBeenCalledOnce())
  })

  it("exposes pre-press model readiness without loading the controller", async () => {
    const fake = fakeController()
    const load = vi.fn(async () => fake.controller)
    const listener = vi.fn()
    const dictation = lazyDictation({
      load,
      speech: {
        readModel: async () => ({ order: 1, state: { kind: "ready" } }),
        onModel: () => () => {},
      },
    })
    dictation.subscribe(listener)

    await vi.waitFor(() => expect(dictation.snapshot().model).toEqual({ kind: "ready" }))
    expect(load).not.toHaveBeenCalled()
    expect(listener).toHaveBeenCalled()
  })
})
