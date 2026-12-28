import type { Clock } from "../ports/clock.js"
import type { Wire, WireEvents } from "../ports/wire.js"
import { waitForSocketOpen } from "./socket.js"

export class WebSocketWire implements Wire {
  constructor(
    private readonly socket: WebSocket,
    private readonly clock: Clock,
  ) {}

  get isOpen(): boolean {
    return this.socket.readyState === WebSocket.OPEN
  }

  listen(events: WireEvents): void {
    this.socket.addEventListener("error", () => {})
    this.socket.addEventListener("message", (event) => events.text(String(event.data)))
    this.socket.addEventListener("close", (event) =>
      events.closed(event.code, event.reason),
    )
  }

  opened(signal?: AbortSignal): Promise<void> {
    return waitForSocketOpen(this.socket, this.clock, undefined, signal)
  }

  send(text: string): void {
    if (!this.isOpen) throw new Error("WebSocket is not open")
    this.socket.send(text)
  }

  close(): void {
    this.socket.close()
  }
}
