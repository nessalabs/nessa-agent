import { MicrophoneRefused, reserveMicrophone, type CaptureArbiter } from "../../capture"
import { MicrophoneClosed, type DictationMicrophone } from "../application/ports"
import { SAMPLES_A_SECOND } from "../model/sound"
import soundWorklet from "./sound-worklet.js?url&no-inline"

interface SoundPart {
  readonly part: Int16Array
  readonly level: number
}

export function dictationMicrophone(capture: CaptureArbiter): DictationMicrophone {
  return {
    async open(signal, { sound, ended }) {
      const reserved = reserveMicrophone(capture)
      if (!reserved) throw new MicrophoneClosed("busy")
      const captured = await reserved.ask(signal).catch((error: unknown) => {
        throw new MicrophoneClosed(
          error instanceof MicrophoneRefused ? error.refusal : "setup",
        )
      })
      let context: AudioContext | null = null
      let closed = false
      const close = () => {
        if (!closed) {
          closed = true
          signal.removeEventListener("abort", close)
          void context?.close().catch(() => {})
        }
        return captured.release()
      }
      signal.addEventListener("abort", close)
      let whenLost = () => {}
      const lost = new Promise<never>((_, reject) => {
        whenLost = () => reject(new MicrophoneClosed("ended"))
      })
      lost.catch(() => {})
      for (const track of captured.tracks)
        track.addEventListener("ended", () => {
          if (!closed) whenLost()
        })
      const isGone = () =>
        signal.aborted || captured.tracks.some(({ readyState }) => readyState === "ended")
      try {
        if (isGone()) throw new MicrophoneClosed("ended")
        context = new AudioContext({ sampleRate: SAMPLES_A_SECOND })
        if (context.sampleRate !== SAMPLES_A_SECOND)
          throw new Error("another sample rate")
        await Promise.race([
          lost,
          Promise.all([context.resume(), context.audioWorklet.addModule(soundWorklet)]),
        ])
        if (isGone()) throw new MicrophoneClosed("ended")
        const parts = new AudioWorkletNode(context, "nessa-sound-parts", {
          channelCount: 1,
          channelCountMode: "explicit",
        })
        parts.port.onmessage = ({ data }: MessageEvent<SoundPart>) => {
          if (!closed) sound(data.part, data.level)
        }
        context.createMediaStreamSource(captured.stream).connect(parts)
        parts.connect(context.destination)
      } catch (error) {
        close()
        if (error instanceof MicrophoneClosed) throw error
        console.warn("Speech: the microphone could not be read", error)
        throw new MicrophoneClosed("setup")
      }
      whenLost = ended
      return { close }
    },
  }
}
