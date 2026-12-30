import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { createCaptureArbiter } from "../../capture"
import type { OpenMicrophone } from "../application/ports"
import { dictationMicrophone } from "./microphone"

class Track extends EventTarget {
  readyState = "live"
  stop() {
    this.readyState = "ended"
  }
}

let track: Track
let contexts: { closed: boolean; sampleRate: number }[]
let addModule: () => Promise<void>
let port: {
  onmessage: ((event: { data: unknown }) => void) | null
  postMessage: (message: unknown) => void
}

beforeEach(() => {
  track = new Track()
  contexts = []
  port = { onmessage: null, postMessage: vi.fn() }
  addModule = async () => {}
  vi.spyOn(console, "warn").mockImplementation(() => {})
  vi.stubGlobal("navigator", {
    mediaDevices: { getUserMedia: async () => ({ getTracks: () => [track] }) },
  })
  vi.stubGlobal(
    "AudioContext",
    class {
      closed = false
      destination = {}
      audioWorklet = { addModule: () => addModule() }
      constructor(readonly options: { sampleRate: number }) {
        contexts.push(this)
      }
      get sampleRate() {
        return this.options.sampleRate
      }
      async resume() {}
      async close() {
        this.closed = true
      }
      createMediaStreamSource() {
        return { connect() {} }
      }
    },
  )
  vi.stubGlobal(
    "AudioWorkletNode",
    class {
      port = port
      connect() {}
    },
  )
})
afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

const heard = () => ({ sound: vi.fn(), ended: vi.fn() })

it("hears sound until it is closed, then gives the microphone back", async () => {
  const capture = createCaptureArbiter()
  const microphone = dictationMicrophone(capture)
  const told = heard()
  const open = await microphone.open(new AbortController().signal, told)
  expect(contexts[0]!.sampleRate).toBe(16_000)
  port.onmessage?.({ data: { part: Int16Array.of(1), level: 0.5 } })
  expect(told.sound).toHaveBeenCalledExactlyOnceWith(Int16Array.of(1), 0.5)
  await expect(
    microphone.open(new AbortController().signal, heard()),
  ).rejects.toMatchObject({ reason: "busy" })
  open.close()
  port.onmessage?.({ data: { part: Int16Array.of(2), level: 0.5 } })
  expect(told.sound).toHaveBeenCalledOnce()
  expect(track.readyState).toBe("ended")
  expect(contexts[0]!.closed).toBe(true)
  expect(capture.tryReserve().kind).toBe("reserved")
})

it("gives the microphone back at once when it finishes, and hands over the sound still held", async () => {
  const told = heard()
  const open = await dictationMicrophone(createCaptureArbiter()).open(
    new AbortController().signal,
    told,
  )
  const { isReleased, rest } = open.finish()
  expect(isReleased).toBe(true)
  expect(track.readyState).toBe("ended")
  expect(contexts[0]!.closed).toBe(false)
  expect(port.postMessage).toHaveBeenCalledOnce()
  port.onmessage?.({ data: { part: Int16Array.of(3), level: 0.5, isLast: true } })
  await rest
  expect(told.sound).toHaveBeenCalledExactlyOnceWith(Int16Array.of(3), 0.5)
  open.close()
  expect(contexts[0]!.closed).toBe(true)
})

it("tells when the microphone is taken away, but not when it was closed", async () => {
  const told = heard()
  const open = await dictationMicrophone(createCaptureArbiter()).open(
    new AbortController().signal,
    told,
  )
  track.dispatchEvent(new Event("ended"))
  expect(told.ended).toHaveBeenCalledOnce()
  open.close()
  track.dispatchEvent(new Event("ended"))
  expect(told.ended).toHaveBeenCalledOnce()
})

it.each(["ends", "fails"])(
  "gives the microphone back when the attempt %s while sound is set up",
  async (how) => {
    const capture = createCaptureArbiter()
    const attempt = new AbortController()
    let settle = () => {}
    addModule = () =>
      new Promise((resolve, reject) => {
        settle = how === "ends" ? resolve : () => reject(new Error("no worklet"))
      })
    const opening = dictationMicrophone(capture).open(attempt.signal, heard())
    const refused = expect(opening).rejects.toMatchObject({
      reason: how === "ends" ? "ended" : "setup",
    })
    await vi.waitFor(() => expect(contexts).toHaveLength(1))
    if (how === "ends") attempt.abort()
    settle()
    await refused
    expect(track.readyState).toBe("ended")
    expect(contexts[0]!.closed).toBe(true)
    expect(capture.tryReserve().kind).toBe("reserved")
  },
)

it.each(["with an event", "without one"])(
  "refuses a microphone that is lost %s while sound is set up",
  async (how) => {
    const capture = createCaptureArbiter()
    let ready = () => {}
    addModule = () => new Promise((resolve) => (ready = resolve))
    const told = heard()
    const opening = dictationMicrophone(capture).open(new AbortController().signal, told)
    const refused = expect(opening).rejects.toMatchObject({ reason: "ended" })
    await vi.waitFor(() => expect(contexts).toHaveLength(1))
    track.readyState = "ended"
    if (how === "with an event") track.dispatchEvent(new Event("ended"))
    else ready()
    await refused
    expect(told.ended).not.toHaveBeenCalled()
    expect(contexts[0]!.closed).toBe(true)
    expect(capture.tryReserve().kind).toBe("reserved")
  },
)

it.each([
  [
    "while it listens",
    async (open: Promise<OpenMicrophone>) => {
      const microphone = await open
      expect(microphone.finish().isReleased).toBe(false)
      microphone.close()
    },
  ],
  [
    "while sound is set up",
    async (open: Promise<unknown>, end: () => void) => {
      await vi.waitFor(() => expect(contexts).toHaveLength(1))
      end()
      await open.catch(() => {})
    },
  ],
] as const)(
  "[DICTATE-004|unit|unconfirmed-close-is-told] tells once that it may still be on, closed %s",
  async (_, closes) => {
    track.stop = () => {}
    const mayStillBeOn = vi.fn()
    const capture = createCaptureArbiter(mayStillBeOn)
    const attempt = new AbortController()
    await closes(dictationMicrophone(capture).open(attempt.signal, heard()), () =>
      attempt.abort(),
    )
    expect(mayStillBeOn).toHaveBeenCalledOnce()
    expect(capture.tryReserve().kind).toBe("busy")
  },
)
