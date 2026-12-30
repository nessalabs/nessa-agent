import type { CaptureArbiter } from "../../../capture"
import { lazyCode } from "../../lazy/lazy-code"
import {
  TransportRefused,
  type RealtimeTransport,
  type RealtimeTransports,
} from "../application/ports"

type LoadTransport = () => Promise<RealtimeTransport>

const webrtc = lazyCode("Voice", () => import("./webrtc-transport"))
const scripted = lazyCode("Scripted voice", () => import("./scripted-transport"))

export function loadedOnCall(load: LoadTransport): RealtimeTransport {
  return {
    connect: async (call, signal) => {
      const transport = await load().catch((cause: unknown) => {
        console.error("Voice did not load", cause)
        throw new TransportRefused("Couldn’t load voice chat. Reopen Nessa to try again.")
      })
      return transport.connect(call, signal)
    },
  }
}

export function lazyTransports(capture: CaptureArbiter): RealtimeTransports {
  return {
    webrtc: loadedOnCall(async () => (await webrtc.request()).webrtcTransport(capture)),
    scripted: loadedOnCall(async () => (await scripted.request()).scriptedTransport()),
  }
}
