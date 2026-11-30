import { createServer } from "vite"
import { setTimeout as delay } from "node:timers/promises"
import { withEngines } from "./lib/browser.mjs"
import { attempt } from "./lib/cli.mjs"
import { main } from "./lib/run.mjs"

const cases = [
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
  ...["throwing-track-keeps-lease", "live-track-keeps-lease"].map((name) => [
    name,
    {
      stopped: [1, 1],
      states: ["live", "ended"],
      refusal: "busy",
      effects: [1, 1, 1],
      closed: 1,
    },
  ]),
]

async function exercise(name) {
  const { createCaptureArbiter } =
    await import("/src/desktop/capture/application/capture-lease.ts")
  const { webrtcTransport } =
    await import("/src/desktop/voice/adapters/webrtc-transport.ts")
  const { TransportRefused } = await import("/src/desktop/voice/application/ports.ts")
  const deferred = () => {
    let resolve, reject
    const promise = new Promise((yes, no) => {
      resolve = yes
      reject = no
    })
    return { promise, resolve, reject }
  }
  const nextTask = () => new Promise((resolve) => setTimeout(resolve, 0))
  const requests = []
  Object.defineProperty(navigator, "mediaDevices", {
    value: {
      getUserMedia() {
        const request = deferred()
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
  const stream = (onStop = () => {}) => {
    const stopped = [0, 0]
    const tracks = stopped.map((_, i) => ({
      readyState: "live",
      stop() {
        stopped[i]++
        onStop()
        if (i === 0 && name === "throwing-track-keeps-lease")
          throw new Error("fixture stop failed")
        if (i !== 0 || name !== "live-track-keeps-lease") this.readyState = "ended"
      },
    }))
    return { stopped, getTracks: () => tracks }
  }
  const offer = deferred()
  const answer = deferred()
  const answering = deferred()
  const holdAnswer =
    name === "abort-before-answer-finishes" ||
    name === "abort-before-open-answer-finishes"
  let peers = 0
  let audio = 0
  const attachments = []
  let closed = 0
  window.Audio = class {
    constructor() {
      audio++
    }
  }
  window.RTCPeerConnection = class extends EventTarget {
    constructor() {
      super()
      peers++
    }
    addTrack(track, source) {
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
      closed++
    }
  }
  window.AudioContext = class {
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
    const abort = new AbortController()
    let outcome = "pending"
    const result = transport.connect(call, abort.signal).then(
      (connection) => {
        outcome = "published"
        return connection
      },
      (error) => {
        if (!(error instanceof TransportRefused)) throw error
        outcome = error.reason === "microphone-busy" ? "busy" : "refused"
      },
    )
    return { abort, result, outcome: () => outcome }
  }
  if (name === "busy-before-permission") {
    const holder = capture.tryReserve()
    const blocked = start()
    await blocked.result
    const effectsAtRefusal = [audio, requests.length, peers]
    holder.reservation.cancel()
    const accepted = start()
    const whileTracksStop = []
    const live = stream(() => whileTracksStop.push(availability()))
    requests[0].resolve(live)
    const connected = await accepted.result
    const whileTalkOwns = availability()
    connected.close()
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
    let whileTracksUnknown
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
    connection.close()
    connection.close()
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
  connected.close()
  second.abort.abort()
  connected.close()
  return {
    outcomeBeforeGrant,
    retired: retired.stopped,
    liveBeforeClose,
    availabilityBeforeClose,
    availabilityAfterClose: availability(),
    liveAfterClose: live.stopped,
    liveAttachments: attachments.map(({ track, source }) =>
      source === live ? live.getTracks().indexOf(track) : -1,
    ),
    peers,
    closed,
  }
}

await main(
  {
    name: "talk-permission-handoff",
    summary: "Talk's WebRTC adapter with deterministic browser media and peer fixtures",
    defaults: { engine: "chromium,webkit", channel: "bundled" },
  },
  async ({ options, rep, url }) => {
    await withEngines(options, rep, async (engine, browser) => {
      for (const [name, expected] of cases) {
        await attempt(rep, { name, engine }, async () => {
          const page = await browser.newPage()
          const deadline = new AbortController()
          try {
            await page.route(url, (route) =>
              route.fulfill({ contentType: "text/html", body: "" }),
            )
            await page.goto(url)
            const detail = await Promise.race([
              page.evaluate(exercise, name),
              delay(5_000, undefined, { signal: deadline.signal }).then(() => {
                throw new Error("Talk fixture did not settle")
              }),
            ])
            const failures = Object.entries(expected).flatMap(([key, value]) =>
              JSON.stringify(detail[key]) === JSON.stringify(value)
                ? []
                : [
                    `${key}: observed ${JSON.stringify(detail[key])}, expected ${JSON.stringify(value)}`,
                  ],
            )
            return { detail, failures }
          } finally {
            deadline.abort()
            await page.close()
          }
        })
      }
    })
  },
  async () => {
    const server = await createServer({
      configFile: false,
      optimizeDeps: { noDiscovery: true },
      server: { host: "127.0.0.1", port: 0, watch: null, ws: false },
    })
    await server.listen()
    return { url: server.resolvedUrls.local[0], mode: "dev", close: () => server.close() }
  },
)
