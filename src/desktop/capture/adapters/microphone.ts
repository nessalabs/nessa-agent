import type { CaptureArbiter } from "../application/capture-lease"

const ANSWER_TIMEOUT_MS = 20_000

export type MicrophoneRefusal = "ended" | "refused" | "unanswered" | "setup"

export class MicrophoneRefused extends Error {
  constructor(readonly refusal: MicrophoneRefusal) {
    super(refusal)
  }
}

export interface MicrophoneCapture {
  readonly stream: MediaStream
  readonly tracks: readonly MediaStreamTrack[]
  release(): boolean
}

export interface ReservedMicrophone {
  cancel(): void
  ask(signal: AbortSignal): Promise<MicrophoneCapture>
}

function areStopped(tracks: readonly MediaStreamTrack[]): boolean {
  let stopped = true
  for (const track of tracks) {
    try {
      track.stop()
      if (track.readyState !== "ended") stopped = false
    } catch {
      stopped = false
    }
  }
  return stopped
}

export function reserveMicrophone(capture: CaptureArbiter): ReservedMicrophone | null {
  const admission = capture.tryReserve()
  if (admission.kind === "busy") return null
  const { reservation } = admission
  const unconfirmed = (why: string) => {
    console.warn(`Microphone: ${why}`)
    capture.stopUnconfirmed()
  }

  const ask = (signal: AbortSignal) => {
    let held: {
      readonly stream: MediaStream
      readonly tracks: readonly MediaStreamTrack[] | null
    } | null = null
    let released = false
    const stopTracks = (tracks: readonly MediaStreamTrack[]) => {
      const stopped = areStopped(tracks)
      if (!stopped) unconfirmed("release could not be confirmed")
      return stopped
    }
    const finish = (stream: MediaStream, tracks: readonly MediaStreamTrack[]) => {
      const stopped = stopTracks(tracks)
      if (stopped) reservation.acknowledgeStop(stream)
      return stopped
    }
    let stopped = true
    const release = () => {
      if (released) return stopped
      released = true
      if (!held) {
        reservation.cancel()
        return stopped
      }
      const { stream, tracks } = held
      held = null
      reservation.beginRelease(stream)
      stopped = tracks !== null && finish(stream, tracks)
      return stopped
    }
    return new Promise<MicrophoneCapture>((resolve, reject) => {
      const answered = () => {
        clearTimeout(timer)
        signal.removeEventListener("abort", ended)
      }
      const refuse = (refusal: MicrophoneRefusal) => {
        answered()
        release()
        reject(new MicrophoneRefused(refusal))
      }
      const ended = () => refuse("ended")
      const timer = setTimeout(() => refuse("unanswered"), ANSWER_TIMEOUT_MS)
      signal.addEventListener("abort", ended)
      if (signal.aborted) return ended()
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
        console.warn("Microphone: it can’t be asked for", error)
        return refuse("refused")
      }
      asked.then(
        (stream) => {
          const grant = reservation.adopt(stream)
          if (grant === "duplicate") return
          if (grant === "adopted") held = { stream, tracks: null }
          let tracks: MediaStreamTrack[]
          try {
            tracks = stream.getTracks()
          } catch {
            unconfirmed("its tracks could not be read")
            if (grant === "adopted" && !released) refuse("setup")
            return
          }
          if (grant === "stale") {
            stopTracks(tracks)
            return
          }
          if (released) {
            finish(stream, tracks)
            return
          }
          held = { stream, tracks }
          answered()
          resolve({ stream, tracks, release })
        },
        (error: unknown) => {
          if (released) return
          console.warn("Microphone: it was refused", error)
          refuse("refused")
        },
      )
    })
  }
  return { cancel: () => reservation.cancel(), ask }
}
