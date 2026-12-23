import { NessaConnectionClosedError } from "../connection-closed-error.js"
import type { Wire, WireEvents } from "../wire.js"

type Opening = { settle: (error?: Error) => void }

export class FakeWire implements Wire {
  readonly sent: string[] = []
  private state: "connecting" | "open" | "closed" = "connecting"
  private readonly listeners: WireEvents[] = []
  private readonly openings = new Set<Opening>()
  private broken = false

  get isOpen(): boolean {
    return this.state === "open"
  }

  listen(events: WireEvents): void {
    this.listeners.push(events)
  }

  opened(signal?: AbortSignal): Promise<void> {
    if (this.state === "open") return Promise.resolve()
    return new Promise((resolve, reject) => {
      const opening: Opening = {
        settle: (error) => {
          this.openings.delete(opening)
          signal?.removeEventListener("abort", abort)
          if (error) reject(error)
          else resolve()
        },
      }
      const abort = () => opening.settle(new Error("opening cancelled"))
      this.openings.add(opening)
      signal?.addEventListener("abort", abort, { once: true })
      if (signal?.aborted) abort()
    })
  }

  send(text: string): void {
    if (!this.isOpen || this.broken) throw new Error("the wire is not open")
    this.sent.push(text)
  }

  close(): void {
    this.end(1000, "")
  }

  accept(): void {
    if (this.state !== "connecting") return
    this.state = "open"
    for (const opening of [...this.openings]) opening.settle()
  }

  breakSends(): void {
    this.broken = true
  }

  say(text: string): void {
    if (this.isOpen) for (const listener of this.listeners) listener.text(text)
  }

  drop(code = 1006, reason = ""): void {
    this.end(code, reason)
  }

  private end(code: number, reason: string): void {
    if (this.state === "closed") return
    this.state = "closed"
    for (const opening of [...this.openings])
      opening.settle(new NessaConnectionClosedError(code, reason))
    for (const listener of this.listeners) listener.closed(code, reason)
  }
}
