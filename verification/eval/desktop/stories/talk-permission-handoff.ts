import assert from "node:assert/strict"
import { gateway, mock, story } from "../../src/index.ts"
import { routeSourceModules } from "../pages/source-modules.ts"

const CASES: ReadonlyArray<readonly [string, Readonly<Record<string, unknown>>]> = [
  [
    "grant-then-abort",
    {
      stopped: [1, 1],
      peers: 0,
      attached: 0,
      outcome: "refused",
      availability: "reserved",
    },
  ],
  [
    "abort-while-reading-tracks",
    {
      stopped: [1, 1],
      peers: 0,
      attached: 0,
      outcome: "refused",
      whileTracksUnknown: "busy",
      afterConfirmedStop: "reserved",
    },
  ],
  [
    "late-grant-after-reconnect",
    {
      outcomeBeforeGrant: "refused",
      retired: [1, 1],
      liveBeforeClose: [0, 0],
      liveAfterClose: [1, 1],
      liveAttachments: [0, 1],
      peers: 1,
      closed: 1,
      availabilityBeforeClose: "busy",
      availabilityAfterClose: "reserved",
    },
  ],
  [
    "abort-before-answer-finishes",
    { stoppedOnAbort: [1, 1], stopped: [1, 1], peers: 1, closed: 1, outcome: "refused" },
  ],
  [
    "abort-before-open-answer-finishes",
    { stoppedOnAbort: [1, 1], stopped: [1, 1], peers: 1, closed: 1, outcome: "refused" },
  ],
  [
    "busy-before-permission",
    {
      refusal: "busy",
      effectsAtRefusal: [0, 0, 0],
      whileTalkOwns: "busy",
      whileTracksStop: ["busy", "busy"],
      afterConfirmedStop: "reserved",
      stopped: [1, 1],
    },
  ],
  [
    "throwing-track-keeps-lease",
    {
      stopped: [1, 1],
      states: ["live", "ended"],
      refusal: "busy",
      effects: [1, 1, 1],
      closed: 1,
    },
  ],
  [
    "live-track-keeps-lease",
    {
      stopped: [1, 1],
      states: ["live", "ended"],
      refusal: "busy",
      effects: [1, 1, 1],
      closed: 1,
    },
  ],
]

const TALK_SOURCES = [
  "src/desktop/capture/application/capture-lease.ts",
  "src/desktop/voice/adapters/webrtc-transport.ts",
  "src/desktop/voice/application/ports.ts",
] as const

async function exerciseInBrowser(name: string): Promise<Record<string, unknown>> {
  const loadBrowserModule = (specifier: string) => import(specifier)
  const modules = await loadBrowserModule("/__eval-source-modules.js")
  const { createCaptureArbiter } = modules.m0
  const { webrtcTransport } = modules.m1
  const { TransportRefused } = modules.m2

  const deferred = <T>() => {
    let resolve!: (value: T) => void
    let reject!: (reason?: unknown) => void
    const promise = new Promise<T>((yes, no) => {
      resolve = yes
      reject = no
    })
    return { promise, resolve, reject }
  }
  const nextTask = () => new Promise<void>((resolve) => setTimeout(resolve, 0))
  const requests: ReturnType<typeof deferred<unknown>>[] = []
  Object.defineProperty(navigator, "mediaDevices", {
    configurable: true,
    value: {
      getUserMedia() {
        const request = deferred<unknown>()
        requests.push(request)
        return request.promise
      },
    },
  })
  const capture = createCaptureArbiter()
  const availability = () => {
    const admission = capture.tryReserve()
    if (admission.kind === "reserved") admission.reservation.cancel()
    return admission.kind
  }
  const stream = (onStop: () => void = () => {}) => {
    const stopped = [0, 0]
    const tracks = stopped.map((_, i) => ({
      readyState: "live",
      stop() {
        stopped[i] += 1
        onStop()
        if (i === 0 && name === "throwing-track-keeps-lease")
          throw new Error("fixture stop failed")
        if (i !== 0 || name !== "live-track-keeps-lease") this.readyState = "ended"
      },
    }))
    return { stopped, getTracks: () => tracks }
  }
  const offer = deferred<{ sdp: string }>()
  const answer = deferred<void>()
  const answering = deferred<void>()
  const holdAnswer =
    name === "abort-before-answer-finishes" ||
    name === "abort-before-open-answer-finishes"
  let peers = 0
  let audio = 0
  const attachments: { track: unknown; source: unknown }[] = []
  let closed = 0
  ;(window as unknown as Record<string, unknown>).Audio = class {
    constructor() {
      audio += 1
    }
  }
  ;(window as unknown as Record<string, unknown>).RTCPeerConnection = class extends (
    EventTarget
  ) {
    constructor() {
      super()
      peers += 1
    }
    addTrack(track: unknown, source: unknown) {
      attachments.push({ track, source })
    }
    createDataChannel() {
      return Object.assign(new EventTarget(), {
        readyState: name === "abort-before-answer-finishes" ? "connecting" : "open",
      })
    }
    createOffer() {
      return name === "grant-then-abort" ? offer.promise : { sdp: "fixture-offer" }
    }
    async setLocalDescription() {}
    setRemoteDescription() {
      answering.resolve()
      if (holdAnswer) return answer.promise
    }
    close() {
      closed += 1
    }
  }
  ;(window as unknown as Record<string, unknown>).AudioContext = class {
    createAnalyser() {
      return { fftSize: 0 }
    }
    createMediaStreamSource() {
      return { connect() {} }
    }
    async resume() {}
    async close() {}
  }
  window.fetch = async () => new Response("fixture-answer")

  const transport = webrtcTransport(capture)
  const call = { callUrl: "/fixture-answer", clientSecret: "fixture-only" }
  const start = () => {
    const controller = new AbortController()
    let outcome = "pending"
    const result = transport.connect(call, controller.signal).then(
      (connection: { close(): void }) => {
        outcome = "published"
        return connection
      },
      (error: unknown) => {
        if (!(error instanceof TransportRefused)) throw error
        const reason = (error as { reason?: string }).reason
        outcome = reason === "microphone-busy" ? "busy" : "refused"
        return undefined
      },
    )
    return { abort: controller, result, outcome: () => outcome }
  }

  if (name === "busy-before-permission") {
    const holder = capture.tryReserve()
    if (holder.kind !== "reserved") throw new Error("expected initial reservation")
    const blocked = start()
    await blocked.result
    const effectsAtRefusal = [audio, requests.length, peers]
    holder.reservation.cancel()
    const accepted = start()
    const whileTracksStop: string[] = []
    const live = stream(() => whileTracksStop.push(availability()))
    requests[0].resolve(live)
    const connected = await accepted.result
    const whileTalkOwns = availability()
    connected?.close()
    return {
      refusal: blocked.outcome(),
      effectsAtRefusal,
      whileTalkOwns,
      whileTracksStop,
      afterConfirmedStop: availability(),
      stopped: live.stopped,
    }
  }

  const first = start()
  const retired = stream()
  if (name === "abort-while-reading-tracks") {
    let whileTracksUnknown: string | undefined
    requests[0].resolve({
      getTracks() {
        first.abort.abort()
        whileTracksUnknown = availability()
        return retired.getTracks()
      },
    })
    await first.result
    return {
      stopped: retired.stopped,
      peers,
      attached: attachments.length,
      outcome: first.outcome(),
      whileTracksUnknown,
      afterConfirmedStop: availability(),
    }
  }
  if (name === "throwing-track-keeps-lease" || name === "live-track-keeps-lease") {
    requests[0].resolve(retired)
    const connection = await first.result
    connection?.close()
    connection?.close()
    const blocked = start()
    await nextTask()
    const refusal = blocked.outcome()
    const effects = [audio, requests.length, peers]
    blocked.abort.abort()
    await blocked.result
    return {
      stopped: retired.stopped,
      states: retired.getTracks().map((track) => track.readyState),
      refusal,
      effects,
      closed,
    }
  }
  if (name === "grant-then-abort") {
    requests[0].resolve(retired)
    queueMicrotask(() => first.abort.abort())
    await nextTask()
    const atHandoff = {
      stopped: [...retired.stopped],
      peers,
      attached: attachments.length,
    }
    if (peers > 0) offer.reject(new Error("fixture releases the stale offer"))
    await first.result
    return { ...atHandoff, outcome: first.outcome(), availability: availability() }
  }
  if (holdAnswer) {
    requests[0].resolve(retired)
    await answering.promise
    first.abort.abort()
    const stoppedOnAbort = [...retired.stopped]
    answer.resolve()
    await nextTask()
    return {
      stoppedOnAbort,
      stopped: retired.stopped,
      peers,
      closed,
      outcome: first.outcome(),
    }
  }
  first.abort.abort()
  await nextTask()
  const outcomeBeforeGrant = first.outcome()
  const second = start()
  const live = stream()
  requests[1].resolve(live)
  const connected = await second.result
  requests[0].resolve(retired)
  await first.result
  const liveBeforeClose = [...live.stopped]
  const availabilityBeforeClose = availability()
  connected?.close()
  second.abort.abort()
  connected?.close()
  return {
    outcomeBeforeGrant,
    retired: retired.stopped,
    liveBeforeClose,
    availabilityBeforeClose,
    availabilityAfterClose: availability(),
    liveAfterClose: live.stopped,
    liveAttachments: attachments.map(({ track, source }) =>
      source === live ? live.getTracks().indexOf(track as never) : -1,
    ),
    peers,
    closed,
  }
}

export default story(
  {
    rule: "TALK-001",
    scenario: "talk-webrtc-capture-lease-handoff",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: { gateway: gateway.local(), agents: { codex: mock.codex() } },
  },
  async ({ people }) => {
    const baseWindow = await people.owner.window("chromium")
    const origin = new URL(baseWindow.page.url()).origin
    const blankUrl = `${origin}/talk-permission-handoff-eval`

    for (const [name, expected] of CASES) {
      const page = await baseWindow.page.context().newPage()
      const pageErrors: string[] = []
      const consoleErrors: string[] = []
      page.on("pageerror", (error) => pageErrors.push(error.message))
      page.on("console", (msg) => {
        if (msg.type() === "error" && !msg.text().includes("favicon"))
          consoleErrors.push(msg.text())
      })
      try {
        await page.route(blankUrl, (route) =>
          route.fulfill({
            contentType: "text/html",
            body: "<!doctype html><html></html>",
          }),
        )
        await routeSourceModules(page, origin, TALK_SOURCES)
        await page.goto(blankUrl)
        const detail = await page.evaluate(exerciseInBrowser, name)
        for (const [key, value] of Object.entries(expected)) {
          assert.deepEqual(
            Object.hasOwn(detail, key) ? detail[key] : undefined,
            value,
            `${name}.${key}: observed ${JSON.stringify(detail[key])}, expected ${JSON.stringify(value)}`,
          )
        }
        assert.deepEqual(pageErrors, [], `${name} pageErrors`)
        assert.deepEqual(consoleErrors, [], `${name} consoleErrors`)
      } finally {
        await page.close()
      }
    }

    assert.deepEqual(baseWindow.errors(), [])
  },
)
