import type { VoiceCall } from "@nessa/client/internal"
import {
  TransportRefused,
  type RealtimeConnection,
  type RealtimeEvent,
  type RealtimeTransport,
} from "../application/ports"

export function scriptedTransport(
  open: (url: string) => WebSocket = (url) => new WebSocket(url),
): RealtimeTransport {
  return {
    connect(call: VoiceCall, signal: AbortSignal): Promise<RealtimeConnection> {
      return new Promise((resolve, reject) => {
        if (signal.aborted)
          return reject(new TransportRefused("Couldn’t connect the call."))
        const url = new URL(call.callUrl)
        url.searchParams.set("secret", call.clientSecret)
        const socket = open(url.toString())
        let listener: (event: RealtimeEvent) => void = () => {}
        let closedListener: () => void = () => {}
        let closing = false
        let opened = false
        let answered = false
        socket.addEventListener("message", (message) => {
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
            console.warn("The scripted voice sent something unreadable")
          }
        })
        socket.addEventListener("close", () => {
          if (!opened) reject(new TransportRefused("Couldn’t connect the call."))
          else if (!closing) closedListener()
        })
        const aborted = () => {
          closing = true
          socket.close()
          reject(new TransportRefused("Couldn’t connect the call."))
        }
        signal.addEventListener("abort", aborted, { once: true })
        socket.addEventListener("open", () => {
          signal.removeEventListener("abort", aborted)
          if (closing) return
          opened = true
          resolve({
            send: (event) => socket.send(JSON.stringify(event)),
            onEvent: (next) => (listener = next),
            onClosed: (next) => (closedListener = next),
            levels: () => ({ input: 0, output: 0 }),
            setMicrophone: () => {},
            setSpeaker: () => {},
            check: async () => ({
              answered,
              microphoneLive: null,
              audioSent: true,
              microphoneSound: null,
            }),
            close: () => {
              closing = true
              socket.close()
            },
          })
        })
      })
    },
  }
}
