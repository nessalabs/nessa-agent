import { afterEach, describe, expect, it, vi } from "vitest"
import type { VoiceCall } from "@nessa/client/internal"
import { createCaptureArbiter } from "../../../capture"
import { TransportRefused } from "../application/ports"
import { audioBytesIn, tracksLive, webrtcTransport } from "./webrtc-transport"

const call = {
  transport: "webrtc",
  callUrl: "https://example.test/call",
  clientSecret: "ek_1",
  expiresAt: 0,
  model: "m",
} as unknown as VoiceCall

function track() {
  const media = {
    readyState: "live",
    stop: vi.fn(() => {
      media.readyState = "ended"
    }),
  }
  return media
}

afterEach(() => {
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
})

describe("webrtcTransport", () => {
  it("does not ask for the microphone on an already aborted attempt", async () => {
    const capture = createCaptureArbiter()
    const tryReserve = vi.spyOn(capture, "tryReserve")
    const getUserMedia = vi.fn()
    vi.stubGlobal("navigator", { mediaDevices: { getUserMedia } })
    vi.stubGlobal("Audio", class {})
    const abort = new AbortController()
    abort.abort()
    await expect(
      webrtcTransport(capture).connect(call, abort.signal),
    ).rejects.toBeInstanceOf(TransportRefused)
    expect(tryReserve).not.toHaveBeenCalled()
    expect(getUserMedia).not.toHaveBeenCalled()
  })

  it("refuses occupied capture before any browser construction or permission", async () => {
    const capture = createCaptureArbiter()
    const holder = capture.tryReserve()
    const getUserMedia = vi.fn()
    const browserAudio = vi.fn()
    const peer = vi.fn()
    vi.stubGlobal("navigator", { mediaDevices: { getUserMedia } })
    vi.stubGlobal("Audio", browserAudio)
    vi.stubGlobal("RTCPeerConnection", peer)
    await expect(
      webrtcTransport(capture).connect(call, new AbortController().signal),
    ).rejects.toMatchObject({ reason: "microphone-busy" })
    expect(browserAudio).not.toHaveBeenCalled()
    expect(getUserMedia).not.toHaveBeenCalled()
    expect(peer).not.toHaveBeenCalled()
    expect(holder.kind).toBe("reserved")
    expect(capture.tryReserve().kind).toBe("busy")
  })

  it("returns the reservation when audio construction fails before permission", async () => {
    const capture = createCaptureArbiter()
    const getUserMedia = vi.fn()
    vi.stubGlobal("navigator", { mediaDevices: { getUserMedia } })
    vi.stubGlobal(
      "Audio",
      class {
        constructor() {
          throw new Error("fixture has no audio output")
        }
      },
    )
    await expect(
      webrtcTransport(capture).connect(call, new AbortController().signal),
    ).rejects.toThrow("Couldn’t set up the call’s audio")
    expect(getUserMedia).not.toHaveBeenCalled()
    expect(capture.tryReserve().kind).toBe("reserved")
  })

  it("keeps an unreadable granted stream reserved without starting a peer", async () => {
    const capture = createCaptureArbiter()
    const getUserMedia = vi.fn(async () => ({
      getTracks() {
        throw new Error("fixture cannot enumerate the granted tracks")
      },
    }))
    const peer = vi.fn()
    vi.stubGlobal("navigator", { mediaDevices: { getUserMedia } })
    vi.stubGlobal("Audio", class {})
    vi.stubGlobal("RTCPeerConnection", peer)
    vi.spyOn(console, "warn").mockImplementation(() => {})
    const transport = webrtcTransport(capture)
    await expect(transport.connect(call, new AbortController().signal)).rejects.toThrow(
      "Couldn’t set up the call’s audio",
    )
    await expect(
      transport.connect(call, new AbortController().signal),
    ).rejects.toMatchObject({ reason: "microphone-busy" })
    expect(getUserMedia).toHaveBeenCalledOnce()
    expect(peer).not.toHaveBeenCalled()
  })

  it("stops a replayed late stream only once without changing the next reservation", async () => {
    const capture = createCaptureArbiter()
    const abort = new AbortController()
    const microphone = track()
    const stream = { getTracks: vi.fn(() => [microphone]) }
    let deliver: (grant: typeof stream) => void = () => {}
    vi.stubGlobal("navigator", {
      mediaDevices: {
        getUserMedia: () => ({
          then(onGrant: typeof deliver) {
            deliver = onGrant
          },
        }),
      },
    })
    vi.stubGlobal("Audio", class {})
    const connecting = webrtcTransport(capture).connect(call, abort.signal)
    abort.abort()
    await expect(connecting).rejects.toBeInstanceOf(TransportRefused)
    const next = capture.tryReserve()
    if (next.kind !== "reserved") throw new Error("Expected the next reservation")
    deliver(stream)
    deliver(stream)
    expect(stream.getTracks).toHaveBeenCalledOnce()
    expect(microphone.stop).toHaveBeenCalledOnce()
    expect(next.reservation.adopt({})).toBe("adopted")
    expect(capture.tryReserve().kind).toBe("busy")
  })

  it.each([
    () => {
      throw new TypeError("no microphone API")
    },
    () => Promise.reject(new DOMException("denied", "NotAllowedError")),
  ])(
    "refuses a microphone request that fails before any peer exists (%#)",
    async (ask) => {
      const capture = createCaptureArbiter()
      const peer = vi.fn()
      vi.stubGlobal("navigator", { mediaDevices: { getUserMedia: ask } })
      vi.stubGlobal("Audio", class {})
      vi.stubGlobal("RTCPeerConnection", peer)
      vi.spyOn(console, "warn").mockImplementation(() => {})
      await expect(
        webrtcTransport(capture).connect(call, new AbortController().signal),
      ).rejects.toMatchObject({
        name: "TransportRefused",
        sentence: expect.stringContaining("Nessa can’t use the microphone."),
      })
      expect(peer).not.toHaveBeenCalled()
      expect(capture.tryReserve().kind).toBe("reserved")
    },
  )

  it("lets go of the microphone when setting up the call throws", async () => {
    const microphone = track()
    const capture = createCaptureArbiter()
    const closed = vi.fn()
    vi.stubGlobal("navigator", {
      mediaDevices: { getUserMedia: async () => ({ getTracks: () => [microphone] }) },
    })
    vi.stubGlobal(
      "Audio",
      class {
        autoplay = false
        srcObject: unknown = null
      },
    )
    vi.stubGlobal(
      "RTCPeerConnection",
      class {
        close = closed
      },
    )
    vi.stubGlobal(
      "AudioContext",
      class {
        constructor() {
          throw new Error("no audio device")
        }
      },
    )
    await expect(
      webrtcTransport(capture).connect(call, new AbortController().signal),
    ).rejects.toThrow("Couldn’t set up the call’s audio")
    expect(microphone.stop).toHaveBeenCalledOnce()
    expect(closed).toHaveBeenCalledOnce()
    expect(capture.tryReserve().kind).toBe("reserved")
  })

  it("gives up on a microphone macOS never answers for, and stops it if it comes later", async () => {
    vi.useFakeTimers()
    try {
      const microphone = track()
      const capture = createCaptureArbiter()
      let grant: (stream: unknown) => void = () => {}
      vi.stubGlobal("navigator", {
        mediaDevices: {
          getUserMedia: () => new Promise((resolve) => (grant = resolve)),
        },
      })
      vi.stubGlobal("Audio", class {})
      const connecting = webrtcTransport(capture).connect(
        call,
        new AbortController().signal,
      )
      const outcome = expect(connecting).rejects.toThrow(
        "macOS didn’t answer for the microphone",
      )
      await vi.advanceTimersByTimeAsync(20_000)
      await outcome
      const next = capture.tryReserve()
      expect(next.kind).toBe("reserved")
      grant({ getTracks: () => [microphone] })
      await vi.advanceTimersByTimeAsync(0)
      expect(microphone.stop).toHaveBeenCalledOnce()
      expect(capture.tryReserve().kind).toBe("busy")
    } finally {
      vi.useRealTimers()
    }
  })

  it.each([
    [
      "the network fails",
      () => Promise.reject(new TypeError("offline")),
      "Couldn’t reach OpenAI",
    ],
    [
      "OpenAI refuses",
      async () => new Response("no", { status: 400 }),
      "OpenAI didn’t accept the call",
    ],
  ])("says where the call failed when %s", async (_, answer, sentence) => {
    const microphone = track()
    vi.stubGlobal("navigator", {
      mediaDevices: { getUserMedia: async () => ({ getTracks: () => [microphone] }) },
    })
    vi.stubGlobal("Audio", class {})
    vi.stubGlobal(
      "RTCPeerConnection",
      class {
        addEventListener() {}
        addTrack() {}
        createDataChannel() {
          return { addEventListener() {}, readyState: "connecting" }
        }
        createOffer = async () => ({ type: "offer", sdp: "v=0" })
        setLocalDescription = async () => {}
        close() {}
      },
    )
    vi.stubGlobal(
      "AudioContext",
      class {
        createAnalyser = () => ({ fftSize: 0, getFloatTimeDomainData() {} })
        createMediaStreamSource = () => ({ connect() {} })
        resume = async () => {}
        close = async () => {}
      },
    )
    vi.stubGlobal("fetch", answer)
    vi.spyOn(console, "warn").mockImplementation(() => {})
    await expect(
      webrtcTransport(createCaptureArbiter()).connect(call, new AbortController().signal),
    ).rejects.toThrow(sentence)
    expect(microphone.stop).toHaveBeenCalledOnce()
  })

  it("checks whether audio is going out and the microphone gives sound", async () => {
    vi.useFakeTimers()
    try {
      let bytes = 100
      let level = 0.5
      let statsFail = false
      const channel = {
        readyState: "connecting",
        listeners: new Map<string, () => void>(),
        addEventListener(type: string, run: () => void) {
          this.listeners.set(type, run)
        },
        removeEventListener() {},
      }
      vi.stubGlobal("navigator", {
        mediaDevices: {
          getUserMedia: async () => ({
            getTracks: () => [track()],
            getAudioTracks: () => [{ readyState: "live", muted: false }],
          }),
        },
      })
      vi.stubGlobal("Audio", class {})
      vi.stubGlobal(
        "RTCPeerConnection",
        class {
          addEventListener() {}
          addTrack() {}
          createDataChannel() {
            return channel
          }
          createOffer = async () => ({ type: "offer", sdp: "v=0" })
          setLocalDescription = async () => {}
          setRemoteDescription = async () => {
            channel.readyState = "open"
          }
          getStats = async () => {
            if (statsFail) throw new Error("no stats")
            return new Map([
              ["a", { type: "outbound-rtp", kind: "audio", bytesSent: bytes }],
            ])
          }
          close() {}
        },
      )
      vi.stubGlobal(
        "AudioContext",
        class {
          state = "running"
          createAnalyser = () => ({
            fftSize: 4,
            getFloatTimeDomainData(samples: Float32Array) {
              samples.fill(level)
            },
          })
          createMediaStreamSource = () => ({ connect() {} })
          resume = async () => {}
          close = async () => {}
        },
      )
      vi.stubGlobal("fetch", async () => new Response("v=0", { status: 201 }))
      const connection = await webrtcTransport(createCaptureArbiter()).connect(
        call,
        new AbortController().signal,
      )
      const sending = connection.check()
      bytes = 200
      await vi.advanceTimersByTimeAsync(1_100)
      expect(await sending).toEqual({
        answered: false,
        microphoneLive: true,
        audioSent: true,
        microphoneSound: true,
      })
      level = 0
      const stalled = connection.check()
      await vi.advanceTimersByTimeAsync(1_100)
      expect(await stalled).toEqual({
        answered: false,
        microphoneLive: true,
        audioSent: false,
        microphoneSound: false,
      })
      statsFail = true
      const unread = connection.check()
      await vi.advanceTimersByTimeAsync(1_100)
      expect((await unread).audioSent).toBeNull()
      connection.close()
      expect(await connection.check()).toEqual({
        answered: false,
        microphoneLive: false,
        audioSent: false,
        microphoneSound: false,
      })
    } finally {
      vi.useRealTimers()
    }
  })
})

describe("the call's own audio statistics", () => {
  it("counts outgoing audio bytes under either name for its kind", () => {
    expect(
      audioBytesIn([
        { type: "outbound-rtp", kind: "audio", bytesSent: 100 },
        { type: "outbound-rtp", mediaType: "audio", bytesSent: 20 },
        { type: "outbound-rtp", bytesSent: 3 },
        { type: "outbound-rtp", kind: "video", bytesSent: 999 },
        { type: "inbound-rtp", kind: "audio", bytesSent: 999 },
      ]),
    ).toBe(123)
  })

  it("says nothing when no report counts outgoing audio", () => {
    expect(audioBytesIn([])).toBeNull()
    expect(audioBytesIn([{ type: "transport", bytesSent: 5 }])).toBeNull()
    expect(audioBytesIn([{ type: "outbound-rtp", kind: "audio" }])).toBeNull()
  })

  it("calls a microphone live only while every track is live and unmuted", () => {
    expect(tracksLive([])).toBeNull()
    expect(tracksLive([{ readyState: "live", muted: false }])).toBe(true)
    expect(tracksLive([{ readyState: "live", muted: true }])).toBe(false)
    expect(tracksLive([{ readyState: "ended", muted: false }])).toBe(false)
  })
})
