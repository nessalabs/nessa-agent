import type { Ending, Part } from "../domain/model/follow.js"
import type { FollowHeard, FollowLink, FollowTiming, LinkHeard } from "./follow-link.js"

export type FakeRefusal = { readonly code: string }

export class FakeFollowGateway<
  Change = number,
  Refusal = FakeRefusal,
> implements FollowLink<Change, Refusal> {
  readonly opened: { readonly open: number; readonly after: string | undefined }[] = []
  readonly served = new Map<number, FollowHeard<Change, Refusal>>()
  readonly strayStops: number[] = []
  listeners = 0
  whenOpened: (() => void) | undefined
  whenStopped: (() => void) | undefined
  breaks: { [call in "watch" | "open" | "stop" | "unwatch"]?: Error } = {}
  private gone: { readonly refusal: Refusal } | undefined
  private heard: LinkHeard<Refusal> | undefined

  constructor(private connected = true) {}

  watch(heard: LinkHeard<Refusal>): () => void {
    if (this.breaks.watch) throw this.breaks.watch
    this.listeners += 1
    this.heard = heard
    if (this.gone) heard.gone(this.gone.refusal)
    else heard.connected(this.connected)
    return () => {
      this.listeners -= 1
      this.heard = undefined
      if (this.breaks.unwatch) throw this.breaks.unwatch
    }
  }

  open(
    open: number,
    after: string | undefined,
    heard: FollowHeard<Change, Refusal>,
  ): void {
    this.opened.push({ open, after })
    this.served.set(open, heard)
    if (this.breaks.open) throw this.breaks.open
    this.whenOpened?.()
  }

  stop(open: number): void {
    if (this.breaks.stop) throw this.breaks.stop
    this.whenStopped?.()
    if (!this.served.delete(open)) this.strayStops.push(open)
  }

  connect(connected: boolean): void {
    this.connected = connected
    if (!connected) this.served.clear()
    this.heard?.connected(connected)
  }

  giveUp(refusal: Refusal): void {
    this.connected = false
    this.gone = { refusal }
    this.served.clear()
    this.heard?.gone(refusal)
  }

  isConnected(): boolean {
    return this.connected
  }

  newest(): number | undefined {
    return [...this.served.keys()].at(-1)
  }

  tell(...parts: readonly Part<Change>[]): void {
    for (const part of parts) {
      const open = this.newest()
      if (open !== undefined) this.served.get(open)?.part(part)
    }
  }

  end(ending: Ending<Refusal>): void {
    const open = this.newest()
    if (open === undefined) return
    const heard = this.served.get(open)
    this.served.delete(open)
    heard?.ended(ending)
  }

  leaveUnanswered(): void {
    const open = this.newest()
    if (open !== undefined) this.served.get(open)?.unanswered()
  }
}

export class FakeFollowTiming implements FollowTiming {
  broken: Error | undefined
  private now = 0
  private readonly timers = new Set<{ readonly at: number; readonly run: () => void }>()

  constructor(readonly chance: () => number = () => 1) {}

  after(ms: number, run: () => void): () => void {
    if (this.broken) throw this.broken
    const timer = { at: this.now + ms, run }
    this.timers.add(timer)
    return () => this.timers.delete(timer)
  }

  waits(): readonly number[] {
    return [...this.timers].map((timer) => timer.at - this.now)
  }

  pass(ms: number): void {
    const until = this.now + ms
    for (;;) {
      const [next] = [...this.timers]
        .filter((timer) => timer.at <= until)
        .sort((one, other) => one.at - other.at)
      if (!next) break
      this.now = next.at
      this.timers.delete(next)
      next.run()
    }
    this.now = until
  }
}
