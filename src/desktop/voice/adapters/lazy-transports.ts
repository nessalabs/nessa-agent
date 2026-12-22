import type { CaptureArbiter } from "../../capture"
import type { RealtimeTransport, RealtimeTransports } from "../application/ports"

function loadedOnCall(load: () => Promise<RealtimeTransport>): RealtimeTransport {
  return { connect: async (call, signal) => (await load()).connect(call, signal) }
}

export function lazyTransports(capture: CaptureArbiter): RealtimeTransports {
  return {
    webrtc: loadedOnCall(async () =>
      (await import("./webrtc-transport")).webrtcTransport(capture),
    ),
    scripted: loadedOnCall(async () =>
      (await import("./scripted-transport")).scriptedTransport(),
    ),
  }
}
