/**
 * A call to OpenAI's realtime API over WebRTC (`VoiceTransport.webrtc`):
 * the microphone goes up as a track, the voice comes back as one played
 * through an audio element, and realtime events travel on the `oai-events`
 * data channel. The offer is posted to the gateway-named `callUrl` with the
 * short-lived secret; the saved key never reaches the window.
 *
 * Levels are read from an analyser on each stream: the root mean square of
 * its waveform, scaled and capped to 0–1.
 */
import type { VoiceCall } from "@nessa/client/internal"
import type { CaptureArbiter } from "../../capture"
import {
  TransportRefused,
  type RealtimeConnection,
  type RealtimeEvent,
  type RealtimeTransport,
} from "../application/ports"

/** How long `check` watches the call's audio for. */
const CHECK_MS = 1_000

/** A level the microphone counts as sound at, above a quiet room's hiss. */
const SOUND_LEVEL = 0.02

/**
 * Audio bytes the call has sent so far, from the peer's own statistics; null
 * when they hold no count for outgoing audio, which says nothing either way.
 * Older WebKit names the stream's kind `mediaType`, and a report with neither
 * name on a call that only carries audio is that audio.
 */
export function audioBytesIn(reports: Iterable<unknown>): number | null {
  let sent: number | null = null
  for (const report of reports) {
    const stat = report as {
      type?: unknown
      kind?: unknown
      mediaType?: unknown
      bytesSent?: unknown
    }
    if (stat.type !== "outbound-rtp") continue
    const kind = stat.kind ?? stat.mediaType
    if (kind !== undefined && kind !== "audio") continue
    if (typeof stat.bytesSent !== "number") continue
    sent = (sent ?? 0) + stat.bytesSent
  }
  return sent
}

async function audioBytesSent(peer: RTCPeerConnection): Promise<number | null> {
  return audioBytesIn((await peer.getStats()).values())
}

/** Whether every microphone track is live and not muted by the system; null with no track. */
export function tracksLive(
  tracks: readonly { readonly readyState: string; readonly muted: boolean }[],
): boolean | null {
  if (tracks.length === 0) return null
  return tracks.every((track) => track.readyState === "live" && !track.muted)
}

/** How long the data channel has to open after the answer. */
const OPEN_TIMEOUT_MS = 15_000

/**
 * How long macOS has to answer for the microphone. WebKit's request has no
 * limit of its own: unanswered, a call would say "Connecting…" forever.
 */
const MICROPHONE_TIMEOUT_MS = 20_000

/** Where a call that failed to connect got to, each with what to tell the person. */
type Stage = "setup" | "offer" | "answer" | "open"

interface MicrophoneCapture {
  readonly stream: MediaStream
  readonly tracks: readonly MediaStreamTrack[]
}

const failed: Record<Stage, string> = {
  setup: "Couldn’t set up the call’s audio on this Mac. Try again.",
  offer: "Couldn’t reach OpenAI to connect the call. Check the connection and try again.",
  answer: "OpenAI didn’t accept the call. Try again.",
  open: "OpenAI accepted the call but never opened it. Try again.",
}

const microphoneRefused =
  "Nessa can’t use the microphone. Allow it in System Settings › Privacy & Security › Microphone."

const microphoneUnanswered =
  "macOS didn’t answer for the microphone. Check System Settings › Privacy & Security › Microphone, then try again."

const microphoneBusy = "The microphone is in use in Nessa. Try again when it’s free."

const callEnded = "Couldn’t connect the call. Try again."

function stopTracks(tracks: readonly MediaStreamTrack[]): boolean {
  let stopped = true
  for (const track of tracks) {
    try {
      track.stop()
      if (track.readyState !== "ended") stopped = false
    } catch {
      stopped = false
    }
  }
  if (!stopped) console.warn("Voice: microphone release could not be confirmed")
  return stopped
}

function meter(context: AudioContext, stream: MediaStream): () => number {
  const analyser = context.createAnalyser()
  analyser.fftSize = 512
  context.createMediaStreamSource(stream).connect(analyser)
  const samples = new Float32Array(analyser.fftSize)
  return () => {
    analyser.getFloatTimeDomainData(samples)
    let sum = 0
    for (const sample of samples) sum += sample * sample
    return Math.min(1, Math.sqrt(sum / samples.length) * 4)
  }
}

export function webrtcTransport(capture: CaptureArbiter): RealtimeTransport {
  return {
    async connect(call: VoiceCall, signal: AbortSignal): Promise<RealtimeConnection> {
      if (signal.aborted) throw new TransportRefused(callEnded)
      const admission = capture.tryReserve()
      if (admission.kind === "busy")
        throw new TransportRefused(microphoneBusy, "microphone-busy")
      const { reservation } = admission
      let audio: HTMLAudioElement
      try {
        audio = new Audio()
        audio.autoplay = true
      } catch {
        reservation.cancel()
        throw new TransportRefused(failed.setup)
      }
      if (signal.aborted) {
        reservation.cancel()
        throw new TransportRefused(callEnded)
      }
      let microphoneCapture: {
        readonly stream: MediaStream
        readonly tracks: readonly MediaStreamTrack[] | null
      } | null = null
      let peer: RTCPeerConnection | null = null
      let context: AudioContext | null = null
      let input = () => 0
      let output = () => 0
      let listener: (event: RealtimeEvent) => void = () => {}
      let closedListener: () => void = () => {}
      let cancelPermission: (() => void) | null = null
      let released = false
      const finishCapture = ({ stream, tracks }: MicrophoneCapture) => {
        if (stopTracks(tracks)) reservation.acknowledgeStop(stream)
      }
      const release = () => {
        if (released) return false
        released = true
        signal.removeEventListener("abort", aborted)
        if (microphoneCapture) {
          const { stream, tracks } = microphoneCapture
          reservation.beginRelease(stream)
          if (tracks) finishCapture({ stream, tracks })
          microphoneCapture = null
        } else {
          reservation.cancel()
        }
        audio.srcObject = null
        peer?.close()
        void context?.close().catch(() => {})
        return true
      }
      const aborted = () => {
        if (cancelPermission) cancelPermission()
        else release()
      }
      signal.addEventListener("abort", aborted)
      const captured = await new Promise<MicrophoneCapture>((resolve, reject) => {
        const finishPermission = () => {
          clearTimeout(timer)
          cancelPermission = null
        }
        const refuse = (sentence: string) => {
          finishPermission()
          release()
          reject(new TransportRefused(sentence))
        }
        const timer = setTimeout(
          () => refuse(microphoneUnanswered),
          MICROPHONE_TIMEOUT_MS,
        )
        cancelPermission = () => refuse(callEnded)
        let asked: Promise<MediaStream>
        try {
          asked = navigator.mediaDevices.getUserMedia({
            audio: {
              echoCancellation: true,
              noiseSuppression: true,
              autoGainControl: true,
            },
          })
        } catch (error) {
          console.warn("Voice: the microphone can’t be asked for", error)
          return refuse(microphoneRefused)
        }
        asked.then(
          (stream) => {
            const grant = reservation.adopt(stream)
            if (grant === "duplicate") return
            if (grant === "adopted") microphoneCapture = { stream, tracks: null }
            let tracks: MediaStreamTrack[]
            try {
              tracks = stream.getTracks()
            } catch {
              console.warn("Voice: microphone tracks could not be read")
              if (grant === "adopted" && !released) refuse(failed.setup)
              return
            }
            if (grant === "stale") {
              stopTracks(tracks)
              return
            }
            const adopted = { stream, tracks }
            if (released) {
              finishCapture(adopted)
              return
            }
            microphoneCapture = adopted
            finishPermission()
            resolve(adopted)
          },
          (error: unknown) => {
            if (released) return
            console.warn("Voice: the microphone was refused", error)
            refuse(microphoneRefused)
          },
        )
      })
      if (released) throw new TransportRefused(callEnded)
      const { stream: microphone, tracks: microphoneTracks } = captured

      let opened = false
      let answered = false
      let channel: RTCDataChannel
      let stage: Stage = "setup"
      try {
        const connection = new RTCPeerConnection()
        peer = connection
        const meters = new AudioContext()
        context = meters
        // A context made away from a click starts suspended, and its meters
        // then read silence. A call is reason enough to run it.
        void meters.resume().catch(() => {})
        input = meter(meters, microphone)
        connection.addEventListener("track", (event) => {
          const [stream] = event.streams
          if (!stream || released) return
          audio.srcObject = stream
          output = meter(meters, stream)
        })
        for (const track of microphoneTracks) connection.addTrack(track, microphone)
        channel = connection.createDataChannel("oai-events")
        channel.addEventListener("message", (message) => {
          answered = true
          try {
            const event: unknown = JSON.parse(String(message.data))
            if (
              typeof event === "object" &&
              event !== null &&
              typeof (event as { type?: unknown }).type === "string"
            )
              listener(event as RealtimeEvent)
          } catch {
            console.warn("The voice call sent something unreadable")
          }
        })
        // After it opened, the far side or the network ending the call is a drop.
        const ended = () => {
          if (opened && release()) closedListener()
        }
        channel.addEventListener("close", ended)
        connection.addEventListener("connectionstatechange", () => {
          if (
            connection.connectionState === "failed" ||
            connection.connectionState === "closed"
          )
            ended()
        })
        const offer = await connection.createOffer()
        await connection.setLocalDescription(offer)
        stage = "offer"
        const response = await fetch(call.callUrl, {
          method: "POST",
          body: offer.sdp,
          headers: {
            Authorization: `Bearer ${call.clientSecret}`,
            "Content-Type": "application/sdp",
          },
          signal: AbortSignal.any([signal, AbortSignal.timeout(OPEN_TIMEOUT_MS)]),
        })
        stage = "answer"
        if (!response.ok) throw new Error(`call refused (${response.status})`)
        const answer = await response.text()
        if (released) throw new Error("ended while connecting")
        await connection.setRemoteDescription({ type: "answer", sdp: answer })
        if (released) throw new Error("ended while connecting")
        stage = "open"
        await new Promise<void>((resolve, reject) => {
          if (channel.readyState === "open") return resolve()
          const timer = setTimeout(() => reject(new Error("timed out")), OPEN_TIMEOUT_MS)
          const stop = () => {
            clearTimeout(timer)
            reject(new Error("closed while opening"))
          }
          channel.addEventListener("close", stop, { once: true })
          signal.addEventListener("abort", stop, { once: true })
          channel.addEventListener(
            "open",
            () => {
              clearTimeout(timer)
              channel.removeEventListener("close", stop)
              signal.removeEventListener("abort", stop)
              resolve()
            },
            { once: true },
          )
        })
        if (released) throw new Error("ended while connecting")
      } catch (error) {
        // An ended call is not a failure to tell anyone about.
        const ended = signal.aborted
        release()
        if (!ended) console.warn(`Voice: the call failed at ${stage}`, error)
        throw new TransportRefused(ended ? callEnded : failed[stage])
      }
      opened = true
      return {
        send: (event) => {
          if (channel.readyState === "open") channel.send(JSON.stringify(event))
        },
        onEvent: (next) => (listener = next),
        onClosed: (next) => (closedListener = next),
        levels: () =>
          released ? { input: 0, output: 0 } : { input: input(), output: output() },
        setMicrophone: (on) => {
          for (const track of microphone.getAudioTracks()) track.enabled = on
        },
        setSpeaker: (on) => {
          audio.muted = !on
        },
        check: async () => {
          const live = peer
          if (released || !live)
            return {
              answered,
              microphoneLive: false,
              audioSent: false,
              microphoneSound: false,
            }
          // A statistics read that fails says nothing either way.
          const before = await audioBytesSent(live).catch(() => null)
          let loudest = 0
          const until = Date.now() + CHECK_MS
          while (Date.now() < until) {
            loudest = Math.max(loudest, input())
            await new Promise((resolve) => setTimeout(resolve, 50))
          }
          const after = await audioBytesSent(live).catch(() => null)
          return {
            answered,
            microphoneLive: tracksLive(microphone.getAudioTracks()),
            audioSent: before === null || after === null ? null : after > before,
            microphoneSound: context?.state === "running" ? loudest >= SOUND_LEVEL : null,
          }
        },
        close: () => void release(),
      }
    },
  }
}
