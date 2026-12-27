import { NessaConnectionClosedError } from "../ports/connection-closed-error.js"
import { isRetryableConnectionError } from "./connect-retry.js"
import { CallFailed } from "./call-errors.js"
import { refusalCode } from "./refusal-code.js"
import {
  SessionErrorCode,
  GuestDialErrorCode,
  OrganizationErrorCode,
  ConnectionCloseReason,
} from "../generated/product.js"

export const GUEST_REFRESH_MIN_MS = 1000
export const GUEST_AWAY_PAUSE_MS = 15_000
export const GUEST_RETRY_MAX_MS = 30_000

/** What a window shows for one personal gateway it reaches through its own gateway. */
export type GuestReachShown = "opening" | "live" | "away" | "ended"

export type GuestReachView<S> = { shown: GuestReachShown; session?: S }

/** What a reach does after a refusal or a close. */
export type GuestReachOutcome = "ended" | "away" | "statement" | "retry"

/** The window's own gateway, the organization's gateway, and how a bridged session opens and ends. */
export type GuestReachPorts<S> = {
  guestKey(): Promise<string>
  attest(
    gatewayKey: string,
    guestKey: string,
    through: string | undefined,
  ): Promise<GuestStatement>
  dial(gatewayKey: string, statement: string): Promise<string>
  hangUp(gatewayKey: string): Promise<void>
  open(path: string, signal: AbortSignal): Promise<S>
  closed(session: S): Promise<unknown>
  close(session: S): void
  outcome(error: unknown): GuestReachOutcome
  readonly startsAgain: boolean
  wait(ms: number, signal: AbortSignal): Promise<void>
}

export type GuestStatement = { statement: string; untilMs: number; serverNowMs: number }

/** Sign again halfway through what is left of the statement, by the organization gateway's clock. */
export function guestRefreshDelay(
  statement: Pick<GuestStatement, "untilMs" | "serverNowMs">,
): number {
  return Math.max(
    GUEST_REFRESH_MIN_MS,
    Math.floor((statement.untilMs - statement.serverNowMs) / 2),
  )
}

const endedDial = new Set<string>([
  GuestDialErrorCode.OrganizationNotLinked,
  GuestDialErrorCode.GuestLimitReached,
])
const endedOrg = new Set<string>([
  OrganizationErrorCode.NoOffer,
  OrganizationErrorCode.NotAMember,
])
const busy = new Set<string>([
  OrganizationErrorCode.Unavailable,
  GuestDialErrorCode.Unavailable,
  SessionErrorCode.Busy,
])
const signAgain = new Set<string>([
  GuestDialErrorCode.StatementExpired,
  GuestDialErrorCode.StatementNotYetValid,
  GuestDialErrorCode.StatementUnknownSigner,
])

export function guestReachOutcome(error: unknown): GuestReachOutcome {
  if (error instanceof NessaConnectionClosedError) {
    if (error.closeReason === ConnectionCloseReason.GuestAway) return "away"
    if (error.closeReason === ConnectionCloseReason.GuestEnded) return "ended"
    return error.retryable ? "retry" : "ended"
  }
  if (error instanceof CallFailed) {
    if (error.reason === "timed_out") return "retry"
    return error.cause === undefined ? "ended" : guestReachOutcome(error.cause)
  }
  const code = refusalCode(error)
  if (code !== undefined) {
    if (endedOrg.has(code) || endedDial.has(code)) return "ended"
    if (signAgain.has(code)) return "statement"
    if (busy.has(code)) return "retry"
  }
  return isRetryableConnectionError(error) ? "retry" : "ended"
}

export type OfferedReaches = {
  readonly items: readonly { readonly gatewayKey: string; readonly through?: string }[]
}

function retryPause(failures: number): number {
  return Math.min(GUEST_RETRY_MAX_MS, 1000 * 2 ** (failures - 1))
}

type Running = { done: Promise<void>; abort: AbortController }

/**
 * One reach per personal gateway the window's newest offers read reaches, from that read until one
 * that no longer does (docs/state/services/auth/auth-guest-bridge.md, "The window"). Whether a read
 * that still reaches an ended gateway starts it again is the ports' to say.
 */
export class GuestReaches<S> {
  private readonly reaches = new Map<string, GuestReach<S>>()
  private readonly endings = new Map<string, Promise<void>>()
  private stopped = false

  constructor(
    private readonly ports: GuestReachPorts<S>,
    private readonly changed: (
      gatewayKey: string,
      view: GuestReachView<S> | undefined,
    ) => void,
  ) {}

  read(offers: OfferedReaches): void {
    if (this.stopped) return
    const reached = new Map(
      offers.items.map((offer) => [offer.gatewayKey, offer.through] as const),
    )
    for (const [gatewayKey, reach] of this.reaches) {
      const again = this.ports.startsAgain && reach.current.shown === "ended"
      const same = reached.has(gatewayKey) && reached.get(gatewayKey) === reach.through
      if (same && !again) continue
      this.reaches.delete(gatewayKey)
      const ending = reach.end()
      this.endings.set(gatewayKey, ending)
      void ending.finally(() => {
        if (this.endings.get(gatewayKey) === ending) this.endings.delete(gatewayKey)
      })
      this.changed(gatewayKey, undefined)
    }
    for (const [gatewayKey, through] of reached) {
      if (this.reaches.has(gatewayKey)) continue
      const reach = new GuestReach(gatewayKey, through, this.ports, (view) => {
        if (this.reaches.get(gatewayKey) === reach) this.changed(gatewayKey, view)
      })
      this.reaches.set(gatewayKey, reach)
      reach.start(this.endings.get(gatewayKey))
    }
  }

  view(gatewayKey: string): GuestReachView<S> | undefined {
    return this.reaches.get(gatewayKey)?.current
  }

  async stop(): Promise<void> {
    this.stopped = true
    const ending = [...this.reaches.values()].map((reach) => reach.end())
    this.reaches.clear()
    await Promise.all([...ending, ...this.endings.values()])
  }
}

class GuestReach<S> {
  current: GuestReachView<S> = { shown: "opening" }
  private running?: Running

  constructor(
    private readonly gatewayKey: string,
    readonly through: string | undefined,
    private readonly ports: GuestReachPorts<S>,
    private readonly changed: (view: GuestReachView<S>) => void,
  ) {}

  start(after: Promise<void> | undefined): void {
    const abort = new AbortController()
    const done = (async () => {
      await after
      await this.run(abort.signal)
    })().catch(() => {})
    this.running = { abort, done }
  }

  async end(): Promise<void> {
    const running = this.running
    this.running = undefined
    running?.abort.abort()
    if (this.current.session !== undefined) this.ports.close(this.current.session)
    await running?.done
    await this.ports.hangUp(this.gatewayKey).catch(() => {})
  }

  private show(view: GuestReachView<S>, signal: AbortSignal): void {
    if (signal.aborted) return
    this.current = view
    this.changed(view)
  }

  private async run(signal: AbortSignal): Promise<void> {
    let guestKey: string | undefined
    let failures = 0
    let signedAgain = false
    while (!signal.aborted) {
      let outcome: GuestReachOutcome
      try {
        guestKey ??= await this.ports.guestKey()
        const { path, refreshMs } = await this.sign(guestKey, signal)
        signedAgain = false
        const session = await this.ports.open(path, signal)
        if (signal.aborted) {
          this.ports.close(session)
          return
        }
        failures = 0
        this.show({ shown: "live", session }, signal)
        outcome = await this.live(session, guestKey, refreshMs, signal)
      } catch (error) {
        outcome = this.ports.outcome(error)
      }
      if (signal.aborted) return
      if (outcome === "ended" || (outcome === "statement" && signedAgain)) {
        this.show({ shown: "ended" }, signal)
        return
      }
      if (outcome === "statement") {
        signedAgain = true
        continue
      }
      if (outcome === "away") {
        this.show({ shown: "away" }, signal)
        await this.ports.wait(GUEST_AWAY_PAUSE_MS, signal)
        this.show({ shown: "opening" }, signal)
        continue
      }
      this.show({ shown: "opening" }, signal)
      failures += 1
      if (failures > 1) {
        await this.ports.wait(retryPause(failures - 1), signal)
      }
    }
  }

  private async sign(
    guestKey: string,
    signal: AbortSignal,
  ): Promise<{ path: string; refreshMs: number }> {
    const signed = await this.ports.attest(this.gatewayKey, guestKey, this.through)
    signal.throwIfAborted()
    const path = await this.ports.dial(this.gatewayKey, signed.statement)
    signal.throwIfAborted()
    return { path, refreshMs: guestRefreshDelay(signed) }
  }

  private async live(
    session: S,
    guestKey: string,
    firstRefreshMs: number,
    signal: AbortSignal,
  ): Promise<GuestReachOutcome> {
    let refreshMs = firstRefreshMs
    let failures = 0
    const ticks = new AbortController()
    const stop = () => ticks.abort()
    signal.addEventListener("abort", stop, { once: true })
    const closed = this.ports.closed(session).then(this.ports.outcome, this.ports.outcome)
    try {
      for (;;) {
        const tick = this.ports.wait(refreshMs, ticks.signal).then(() => "tick" as const)
        const next = await Promise.race([closed, tick])
        if (next !== "tick") return next
        try {
          refreshMs = (await this.sign(guestKey, signal)).refreshMs
          failures = 0
        } catch (error) {
          if (signal.aborted) throw error
          if (this.ports.outcome(error) === "ended") {
            this.ports.close(session)
            return "ended"
          }
          failures += 1
          refreshMs = retryPause(failures)
        }
      }
    } finally {
      ticks.abort()
      signal.removeEventListener("abort", stop)
    }
  }
}
