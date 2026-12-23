import { pauseMs } from "../domain/model/follow-pause.js"
import {
  canOpen,
  connected,
  ended,
  FOLLOW_STEADY_MS,
  left,
  lost,
  newFollow,
  opened,
  opensAfter,
  received,
  rested,
  stateOf,
  steady,
  take,
  thrown,
  unanswered,
  type Follow,
  type FollowState,
  type Taken,
} from "../domain/model/follow.js"
import type { FollowLink, FollowTiming } from "../ports/follow-link.js"

export interface FollowOptions {
  readonly after?: string
  readonly signal?: AbortSignal
  readonly onState?: (state: FollowState, code?: string) => void
}

export interface Following<Change> extends AsyncIterableIterator<Taken<Change>> {
  return(): Promise<IteratorResult<Taken<Change>>>
  throw(error?: unknown): Promise<IteratorResult<Taken<Change>>>
}

interface Caller<Change> {
  resolve(result: IteratorResult<Taken<Change>>): void
  reject(error: unknown): void
}

const DONE = { done: true, value: undefined } as const

export function following<Change, Refusal>(
  link: FollowLink<Change, Refusal>,
  timing: FollowTiming,
  options: FollowOptions = {},
): Following<Change> {
  const loop = new Loop(link, timing, options)
  return {
    [Symbol.asyncIterator]() {
      return this
    },
    next: () => loop.next(),
    return() {
      loop.leave()
      return Promise.resolve(DONE)
    },
    throw(error) {
      loop.leave()
      return Promise.reject(error)
    },
  }
}

class Loop<Change, Refusal> {
  private follow: Follow<Change, Refusal>
  private readonly callers: Caller<Change>[] = []
  private started = false
  private settling = false
  private showing = false
  private told: { readonly state?: FollowState; readonly code?: string } = {}
  private failure: { readonly error: unknown } | undefined
  private unwatch: (() => void) | undefined
  private endPause: (() => void) | undefined
  private endSteady: (() => void) | undefined

  constructor(
    private readonly link: FollowLink<Change, Refusal>,
    private readonly timing: FollowTiming,
    private readonly options: FollowOptions,
  ) {
    this.follow = newFollow({
      connected: false,
      ...(options.after === undefined ? {} : { after: options.after }),
    })
  }

  next(): Promise<IteratorResult<Taken<Change>>> {
    return new Promise((resolve, reject) => {
      this.callers.push({ resolve, reject })
      this.showing = false
      this.start()
      this.settle()
    })
  }

  readonly leave = (): void => {
    const { follow, stop } = left(this.follow)
    this.stopIf(stop)
    this.follow = follow
    this.release()
    this.settle()
  }

  private start(): void {
    if (this.started) return
    this.started = true
    if (this.options.signal?.aborted) return this.leave()
    this.options.signal?.addEventListener("abort", this.leave)
    this.unwatch = this.link.watch((up) =>
      this.become(up ? connected(this.follow) : lost(this.follow)),
    )
    if (this.isOver()) this.release()
  }

  private release(): void {
    this.options.signal?.removeEventListener("abort", this.leave)
    this.unwatch?.()
    this.unwatch = undefined
  }

  private become(follow: Follow<Change, Refusal>): void {
    this.follow = follow
    this.settle()
  }

  private stopIf(stop: boolean): void {
    if (stop) this.link.stop(this.follow.open)
  }

  private isOver(): boolean {
    return this.follow.phase.at === "over"
  }

  private settle(): void {
    if (this.settling) return
    this.settling = true
    while (this.give() || this.reopen() || this.tell());
    this.settling = false
    this.time()
  }

  private give(): boolean {
    const caller = this.callers[0]
    if (!caller) return false
    const took = take(this.follow)
    if (took) {
      this.follow = took.follow
      this.showing = this.callers.length === 1
      caller.resolve({ done: false, value: took.taken })
    } else {
      const refused = thrown(this.follow)
      if (refused) {
        this.follow = refused.follow
        this.failure = { error: refused.refusal }
        this.release()
      }
      if (!this.isOver()) return false
      if (this.failure) caller.reject(this.failure.error)
      else caller.resolve(DONE)
      this.failure = undefined
    }
    this.callers.shift()
    return true
  }

  private reopen(): boolean {
    const next = canOpen(this.follow) ? opened(this.follow) : undefined
    if (!next) return false
    const { open } = next
    this.follow = next
    this.link.open(open, opensAfter(next), {
      part: (part) => {
        const { follow, stop } = received(this.follow, open, part)
        if (stop) this.link.stop(open)
        this.become(follow)
      },
      ended: (ending) => this.become(ended(this.follow, open, ending)),
      unanswered: () => {
        const { follow, stop } = unanswered(this.follow, open)
        if (stop) this.link.stop(open)
        this.become(follow)
      },
    })
    return true
  }

  private tell(): boolean {
    const now = stateOf(this.follow)
    if (!now || !this.started) return false
    if (now.state === this.told.state && now.code === this.told.code) return false
    if (now.state === "live" && this.showing) return false
    this.told = now
    try {
      this.options.onState?.(now.state, now.code)
    } catch (error) {
      this.failure = { error }
      this.leave()
    }
    return true
  }

  private time(): void {
    const { phase } = this.follow
    const rests = phase.at === "between" && phase.resting !== undefined
    if (!rests) {
      this.endPause?.()
      this.endPause = undefined
    } else {
      this.endPause ??= this.timing.after(
        pauseMs(this.follow, this.timing.chance()),
        () => this.become(rested(this.follow)),
      )
    }
    if (stateOf(this.follow)?.state !== "live") {
      this.endSteady?.()
      this.endSteady = undefined
    } else {
      this.endSteady ??= this.timing.after(FOLLOW_STEADY_MS, () => {
        this.become(steady(this.follow, this.follow.open))
      })
    }
  }
}
