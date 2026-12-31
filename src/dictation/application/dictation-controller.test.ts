import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type {
  DictationNotice,
  HeardWords,
  SpeechModelState,
  ToldModel,
} from "../model/dictation"
import { SAMPLES_A_SECOND } from "../model/sound"
import { DictationController } from "./dictation-controller"
import {
  MicrophoneClosed,
  ModelGone,
  type OpenMicrophone,
  type SpokenDraft,
} from "./ports"

const second = () => new Int16Array(SAMPLES_A_SECOND)
const heard = (settled: string, open = ""): HeardWords => ({ settled, open })

function deferred<T>() {
  let resolve!: (value: T) => void
  let reject!: (error: unknown) => void
  const promise = new Promise<T>((yes, no) => {
    resolve = yes
    reject = no
  })
  return { promise, resolve, reject }
}

interface Asked {
  readonly token: string
  readonly answer: ReturnType<typeof deferred<HeardWords>>
  readonly samples: number
}

function world({ model = { kind: "ready" } as SpeechModelState } = {}) {
  const told: DictationNotice[] = []
  const drafts: Record<string, string> = { a: "", b: "" }
  let speaking: { sessionId: string; mark: SpokenDraft } | null = null
  const watching = new Set<() => void>()
  const kept: { sessionId: string; words: string }[] = []
  const undoable: { sessionId: string; words: string }[] = []
  const hears: Asked[] = []
  const finishes: Asked[] = []
  const stopped: string[] = []
  const opens: ReturnType<typeof deferred<void>>[] = []
  const microphones: {
    readonly signal: AbortSignal
    readonly granted: ReturnType<typeof deferred<OpenMicrophone>>
    readonly sound: (part: Int16Array, level: number) => void
    readonly ended: () => void
    open: boolean
    answered: boolean
    stuck: boolean
    rest: Promise<void>
  }[] = []
  let modelHandler: (told: ToldModel) => void = () => {}
  let host: ToldModel = { order: 0, state: model }
  const next = (state: SpeechModelState) => {
    host = { order: host.order + 1, state }
    return host
  }
  let tokens = 0
  const speech = {
    readModel: vi.fn(async () => host),
    getModel: vi.fn(async () =>
      host.state.kind === "missing"
        ? next({ kind: "getting", received: 0, total: 10 })
        : host,
    ),
    cancelModel: vi.fn(async () => {}),
    onModel: (handler: (told: ToldModel) => void) => {
      modelHandler = handler
      return () => {}
    },
    open: () => {
      const answer = deferred<void>()
      opens.push(answer)
      return answer.promise
    },
    hear: (token: string, sound: Int16Array) => {
      const answer = deferred<HeardWords>()
      hears.push({ token, answer, samples: sound.length })
      return answer.promise
    },
    finish: (token: string, sound: Int16Array) => {
      const answer = deferred<HeardWords>()
      finishes.push({ token, answer, samples: sound.length })
      return answer.promise
    },
    stop: async (token: string) => void stopped.push(token),
  }
  const settleDraft = () => {
    speaking = null
    for (const listener of watching) listener()
  }
  const controller = new DictationController({
    speech,
    microphone: {
      open: (signal, { sound, ended }) => {
        const granted = deferred<OpenMicrophone>()
        const microphone = {
          signal,
          granted,
          sound,
          ended,
          open: false,
          answered: false,
          stuck: false,
          rest: Promise.resolve(),
        }
        microphones.push(microphone)
        signal.addEventListener("abort", () =>
          granted.reject(new MicrophoneClosed("ended")),
        )
        return granted.promise
      },
    },
    drafts: {
      mark: (sessionId, at) => ({ at, revision: drafts[sessionId]?.length ?? null }),
      begin: (sessionId, mark) => {
        if (!Object.hasOwn(drafts, sessionId) || speaking) return false
        speaking = { sessionId, mark }
        return true
      },
      speaking: () => speaking?.sessionId ?? null,
      end: (sessionId, words) => {
        kept.push({ sessionId, words })
        settleDraft()
      },
      cancel: (sessionId, words) => {
        undoable.push({ sessionId, words })
        settleDraft()
      },
      onChange: (listener) => {
        watching.add(listener)
        return () => watching.delete(listener)
      },
    },
    timers: {
      now: () => Date.now(),
      setTimeout: (run, ms) => setTimeout(run, ms),
      clearTimeout: (handle) => clearTimeout(handle as ReturnType<typeof setTimeout>),
    },
    newToken: () => `t${++tokens}`,
    tell: (notice) => told.push(notice),
  })
  const settle = () => vi.advanceTimersByTimeAsync(0)
  const grant = async (index = microphones.length - 1) => {
    const microphone = microphones[index]!
    if (microphone.answered || microphone.signal.aborted) return settle()
    microphone.answered = true
    microphone.open = true
    microphone.granted.resolve({
      finish: () => {
        if (!microphone.stuck) microphone.open = false
        return { isReleased: !microphone.stuck, rest: microphone.rest }
      },
      close: () => {
        if (!microphone.stuck) microphone.open = false
      },
    })
    await settle()
  }
  const listening = async (sessionId = "a") => {
    controller.show(sessionId)
    controller.press(sessionId, 0)
    await settle()
    opens.at(-1)?.resolve()
    await grant()
  }
  return {
    controller,
    speech,
    told,
    kept,
    undoable,
    hears,
    finishes,
    stopped,
    opens,
    microphones,
    settle,
    grant,
    listening,
    next,
    tellModel: (told: ToldModel) => modelHandler(told),
    model: (state: SpeechModelState) => modelHandler(next(state)),
    dropDraft: () => settleDraft(),
    moveDraft: (to: string) => {
      if (speaking) speaking = { ...speaking, sessionId: to }
      for (const listener of watching) listener()
    },
  }
}

const isMicrophoneOpen = (each: ReturnType<typeof world>) =>
  each.microphones.some((microphone) => microphone.open)

beforeEach(() => {
  vi.useFakeTimers()
  vi.spyOn(console, "warn").mockImplementation(() => {})
})
afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

describe("dictation", () => {
  it("puts the words into the chat they were spoken in after Done", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    here.microphones[0]!.sound(second(), 0.4)
    expect(here.controller.level()).toBe(0.4)
    await here.settle()
    here.hears[0]!.answer.resolve(heard("Check", "the to"))
    await here.settle()
    expect(here.controller.snapshot()).toMatchObject({
      phase: "listening",
      sessionId: "a",
      heard: heard("Check", "the to"),
    })
    here.microphones[0]!.sound(new Int16Array(10), 0.1)
    here.controller.done()
    expect(isMicrophoneOpen(here)).toBe(false)
    expect(here.controller.snapshot().phase).toBe("finishing")
    await here.settle()
    expect(here.finishes[0]!.samples).toBe(10)
    here.finishes[0]!.answer.resolve(heard("Check the totals."))
    await here.settle()
    expect(here.kept).toEqual([{ sessionId: "a", words: "Check the totals." }])
    expect(here.controller.snapshot().phase).toBe("idle")
    expect(here.told).toEqual([])
  })

  it("[DICTATE-001|unit|last-words-before-done] hears the sound the microphone still held at Done, and none after it", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    const microphone = here.microphones[0]!
    const rest = deferred<void>()
    microphone.rest = rest.promise
    here.controller.done()
    expect(isMicrophoneOpen(here)).toBe(false)
    await here.settle()
    expect(here.finishes).toEqual([])
    microphone.sound(new Int16Array(1_536), 0.4)
    expect(here.controller.level()).toBe(0)
    rest.resolve()
    await here.settle()
    microphone.sound(new Int16Array(100), 0.4)
    expect(here.finishes.map(({ samples }) => samples)).toEqual([1_536])
  })

  it("goes on without the held sound when it does not come", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    here.microphones[0]!.rest = new Promise(() => {})
    here.controller.done()
    await vi.advanceTimersByTimeAsync(499)
    expect(here.finishes).toEqual([])
    await vi.advanceTimersByTimeAsync(1)
    expect(here.finishes).toHaveLength(1)
  })

  it("asks for nothing when it is cancelled while the held sound is on its way", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    const rest = deferred<void>()
    here.microphones[0]!.rest = rest.promise
    here.controller.done()
    here.controller.cancel()
    rest.resolve()
    await here.settle()
    expect(here.finishes).toEqual([])
    expect(here.kept).toEqual([])
    expect(here.controller.snapshot().phase).toBe("idle")
  })

  it("asks for one answer at a time and hears everything said meanwhile", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    for (let index = 0; index < 45; index += 1) here.microphones[0]!.sound(second(), 0.2)
    await here.settle()
    expect(here.hears).toHaveLength(1)
    here.controller.done()
    here.hears[0]!.answer.resolve(heard("One"))
    await here.settle()
    here.hears[1]!.answer.resolve(heard("One two"))
    await here.settle()
    const samples = [...here.hears, ...here.finishes].map((asked) => asked.samples)
    expect(samples).toEqual([
      SAMPLES_A_SECOND,
      20 * SAMPLES_A_SECOND,
      20 * SAMPLES_A_SECOND,
    ])
    here.hears[2]!.answer.resolve(heard("One two three"))
    await here.settle()
    expect(here.finishes[0]!.samples).toBe(4 * SAMPLES_A_SECOND)
  })

  it("keeps listening when the chat leaves the screen", async () => {
    const here = world()
    await here.settle()
    const leave = here.controller.show("a")
    here.controller.press("a", 0)
    here.opens[0]!.resolve()
    await here.grant()
    leave()
    await here.settle()
    expect(here.controller.snapshot().phase).toBe("listening")
    expect(isMicrophoneOpen(here)).toBe(true)
  })

  it.each(["asking", "getting"] as const)(
    "[DICTATE-003|unit|late-grant-is-closed] stops %s when the chat leaves the screen, and closes a late microphone",
    async (phase) => {
      const here = world(
        phase === "getting" ? { model: { kind: "missing", problem: null } } : {},
      )
      await here.settle()
      const leave = here.controller.show("a")
      here.controller.press("a", 0)
      await here.settle()
      expect(here.controller.snapshot().phase).toBe(phase)
      leave()
      const back = here.controller.show("a")
      await here.settle()
      expect(here.controller.snapshot().phase).toBe(phase)
      back()
      await here.settle()
      expect(here.controller.snapshot().phase).toBe("idle")
      expect(here.speech.cancelModel).not.toHaveBeenCalled()
      here.model({ kind: "ready" })
      await here.settle()
      expect(here.controller.snapshot().phase).toBe("idle")
      expect(here.microphones.every(({ signal }) => signal.aborted)).toBe(true)
      expect(here.told).toEqual([])
    },
  )

  it.each(["asking", "getting"] as const)(
    "[DICTATE-005|unit|closed-panel-stops-listening] stops %s when the window goes away, and lets the model finish",
    async (phase) => {
      const here = world(
        phase === "getting" ? { model: { kind: "missing", problem: null } } : {},
      )
      await here.settle()
      here.controller.press("a", 0)
      await here.settle()
      expect(here.controller.snapshot().phase).toBe(phase)
      here.controller.away()
      here.model({ kind: "ready" })
      await here.settle()
      expect(here.controller.snapshot().phase).toBe("idle")
      expect(here.speech.cancelModel).not.toHaveBeenCalled()
      expect(here.microphones.every(({ signal }) => signal.aborted)).toBe(true)
    },
  )

  it("gets the model on the first press, then listens", async () => {
    const here = world({ model: { kind: "missing", problem: null } })
    await here.settle()
    here.controller.show("a")
    here.controller.press("a", 0)
    await here.settle()
    here.model({ kind: "getting", received: 5, total: 10 })
    expect(here.controller.snapshot()).toMatchObject({
      phase: "getting",
      model: { kind: "getting", received: 5 },
    })
    here.model({ kind: "ready" })
    await here.settle()
    expect(here.controller.snapshot().phase).toBe("asking")
    here.controller.cancel()
    expect(here.controller.snapshot().phase).toBe("idle")
    expect(here.speech.cancelModel).not.toHaveBeenCalled()
  })

  it("stops the download on Cancel and says when it failed", async () => {
    const here = world({ model: { kind: "missing", problem: null } })
    await here.settle()
    here.controller.press("a", 0)
    await here.settle()
    here.controller.cancel()
    expect(here.speech.cancelModel).toHaveBeenCalledOnce()
    here.model({ kind: "missing", problem: null })
    expect(here.told).toEqual([])
    here.controller.press("a", 0)
    await here.settle()
    here.model({ kind: "missing", problem: "not-written" })
    expect(here.controller.snapshot().phase).toBe("idle")
    expect(here.told).toHaveLength(1)
    expect(here.told[0]!.body).toMatch(/space/)
  })

  it("writes nothing on Cancel and offers the words for undo", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    here.microphones[0]!.sound(second(), 0.2)
    await here.settle()
    here.hears[0]!.answer.resolve(heard("", "Never mind"))
    await here.settle()
    here.controller.cancel()
    expect(here.kept).toEqual([])
    expect(here.undoable).toEqual([{ sessionId: "a", words: "Never mind" }])
    expect(isMicrophoneOpen(here)).toBe(false)
    expect(here.stopped).toEqual(["t1"])
  })

  it.each([
    [
      "the microphone stops",
      (here: ReturnType<typeof world>) => here.microphones[0]!.ended(),
    ],
    [
      "the recognizer fails",
      (here: ReturnType<typeof world>) => {
        here.microphones[0]!.sound(second(), 0.2)
        here.hears[1]!.answer.reject(new Error("failed"))
      },
    ],
  ])(
    "[DICTATE-001|unit|words-kept-on-failure] keeps the words when %s",
    async (_, breaks) => {
      const here = world()
      await here.settle()
      await here.listening()
      here.microphones[0]!.sound(second(), 0.2)
      await here.settle()
      here.hears[0]!.answer.resolve(heard("Said so far"))
      await here.settle()
      here.microphones[0]!.sound(second(), 0.2)
      await here.settle()
      breaks(here)
      await here.settle()
      expect(here.kept).toEqual([{ sessionId: "a", words: "Said so far" }])
      expect(here.told).toHaveLength(1)
      expect(isMicrophoneOpen(here)).toBe(false)
    },
  )

  it("asks for no final words when the microphone may still be on", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    here.microphones[0]!.sound(second(), 0.2)
    await here.settle()
    here.hears[0]!.answer.resolve(heard("Said"))
    await here.settle()
    here.microphones[0]!.stuck = true
    here.controller.done()
    await here.settle()
    expect(here.finishes).toEqual([])
    expect(here.kept).toEqual([{ sessionId: "a", words: "Said" }])
    expect(here.controller.snapshot().phase).toBe("idle")
  })

  it("does not take a cancelled download for the one after it", async () => {
    const here = world({ model: { kind: "missing", problem: null } })
    await here.settle()
    here.controller.show("a")
    here.controller.press("a", 0)
    await here.settle()
    const cancelled = here.next({ kind: "missing", problem: null })
    let cancel = () => {}
    here.speech.cancelModel.mockReturnValueOnce(
      new Promise<void>((resolve) => (cancel = resolve)),
    )
    here.controller.cancel()
    here.controller.press("a", 0)
    await here.settle()
    expect(here.speech.getModel).toHaveBeenCalledTimes(1)
    cancel()
    here.tellModel(cancelled)
    await here.settle()
    expect(here.speech.getModel).toHaveBeenCalledTimes(2)
    here.tellModel(cancelled)
    expect(here.controller.snapshot().phase).toBe("getting")
    expect(here.told).toEqual([])
    here.model({ kind: "ready" })
    expect(here.controller.snapshot().phase).toBe("asking")
  })

  it("hears of a model that was ready before the host answered", async () => {
    const here = world({ model: { kind: "missing", problem: null } })
    await here.settle()
    const getting = here.next({ kind: "getting", received: 0, total: 10 })
    here.speech.getModel.mockResolvedValueOnce(getting)
    here.controller.show("a")
    here.controller.press("a", 0)
    here.model({ kind: "ready" })
    await here.settle()
    expect(here.controller.snapshot().phase).toBe("asking")
    expect(here.microphones).toHaveLength(1)
  })

  it("keeps the words when the last answer never comes", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    here.microphones[0]!.sound(second(), 0.2)
    await here.settle()
    here.hears[0]!.answer.resolve(heard("Said"))
    await here.settle()
    here.controller.done()
    await vi.advanceTimersByTimeAsync(20_000)
    expect(here.kept).toEqual([{ sessionId: "a", words: "Said" }])
    here.finishes[0]!.answer.resolve(heard("Said late"))
    await here.settle()
    expect(here.kept).toHaveLength(1)
  })

  it("[DICTATE-004|unit|two-silent-minutes] is done by itself after two minutes without a word", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    await vi.advanceTimersByTimeAsync(119_000)
    here.microphones[0]!.sound(second(), 0.2)
    await here.settle()
    here.hears[0]!.answer.resolve(heard("Word"))
    await here.settle()
    await vi.advanceTimersByTimeAsync(119_000)
    expect(here.controller.snapshot().phase).toBe("listening")
    await vi.advanceTimersByTimeAsync(1_000)
    expect(here.controller.snapshot().phase).toBe("finishing")
  })

  it("[DICTATE-002|unit|follows-its-draft] follows its draft when the chat gets another id, and ends with it", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    here.moveDraft("b")
    expect(here.controller.snapshot().sessionId).toBe("b")
    here.dropDraft()
    expect(here.controller.snapshot().phase).toBe("idle")
    expect(isMicrophoneOpen(here)).toBe(false)
    expect(here.kept).toEqual([])
    expect(here.told).toEqual([])
  })

  it("says so when the chat is gone with words in it", async () => {
    const here = world()
    await here.settle()
    await here.listening()
    here.microphones[0]!.sound(second(), 0.2)
    await here.settle()
    here.hears[0]!.answer.resolve(heard("Said"))
    await here.settle()
    here.dropDraft()
    expect(here.told[0]!.body).toMatch(/chat .* is gone/)
  })

  it.each([
    [new MicrophoneClosed("busy"), /in use/],
    [new MicrophoneClosed("refused"), /can’t use/],
    [new MicrophoneClosed("unanswered"), /didn’t answer/],
    [new MicrophoneClosed("setup"), /can’t hear/],
    [new Error("anything else"), /can’t hear/],
  ])(
    "[DICTATE-003|unit|says-why] says why the microphone did not open",
    async (error, title) => {
      const here = world()
      await here.settle()
      here.controller.press("a", 0)
      here.microphones[0]!.granted.reject(error)
      await here.settle()
      expect(here.controller.snapshot().phase).toBe("idle")
      expect(here.told[0]!.title).toMatch(title)
    },
  )

  it("asks for the model again when it is gone", async () => {
    const here = world()
    await here.settle()
    here.controller.press("a", 0)
    here.opens[0]!.reject(new ModelGone())
    await here.settle()
    expect(here.controller.snapshot().phase).toBe("idle")
    expect(here.microphones[0]!.signal.aborted).toBe(true)
    expect(here.speech.readModel).toHaveBeenCalledTimes(2)
  })
})

function randomOf(seed: number) {
  let state = seed
  return (below: number) => {
    state = (Math.imul(state, 1_103_515_245) + 12_345) & 0x7fff_ffff
    return Math.floor((state / 0x8000_0000) * below)
  }
}

describe("any order of presses, answers and failures", () => {
  it("[DICTATE-004|unit|any-order] holds one microphone, for the live attempt, and writes once per attempt", async () => {
    for (let seed = 1; seed <= 400; seed += 1) {
      const here = world(
        seed % 3 === 0 ? { model: { kind: "missing", problem: null } } : {},
      )
      const random = randomOf(seed)
      const leaves: (() => void)[] = []
      const act = [
        () => here.controller.press(random(2) ? "a" : "b", 0),
        () => leaves.push(here.controller.show(random(2) ? "a" : "b")),
        () => leaves.pop()?.(),
        () => here.controller.done(),
        () => here.controller.cancel(),
        () => here.opens.at(-1)?.resolve(),
        () => here.opens.at(-1)?.reject(new Error("closed")),
        () => here.grant(random(here.microphones.length)),
        () => here.microphones[random(here.microphones.length)]?.sound(second(), 0.1),
        () => here.microphones[random(here.microphones.length)]?.ended(),
        () => here.hears[random(here.hears.length)]?.answer.resolve(heard("w")),
        () => here.hears[random(here.hears.length)]?.answer.reject(new Error("no")),
        () => here.finishes[random(here.finishes.length)]?.answer.resolve(heard("w")),
        () => here.model({ kind: "ready" }),
        () => here.model({ kind: "missing", problem: "damaged" }),
        () => here.dropDraft(),
      ]
      let begun = 0
      let was = "idle"
      for (let step = 0; step < 40; step += 1) {
        const at = random(act.length)
        if (at === 7 && here.microphones.length === 0) continue
        await act[at]!()
        await here.settle()
        const { phase, sessionId } = here.controller.snapshot()
        if (phase === "listening" && was !== "listening") begun += 1
        was = phase
        const open = here.microphones.filter((microphone) => microphone.open)
        const place = `seed ${seed}, step ${step}, act ${at}, ${phase}`
        expect(open.length, place).toBe(phase === "listening" ? 1 : 0)
        expect(sessionId === null, place).toBe(phase === "idle")
        expect(here.kept.length + here.undoable.length, place).toBeLessThanOrEqual(begun)
      }
    }
  })
})
