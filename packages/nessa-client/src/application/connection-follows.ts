import { listsCode, methodRules, type MethodTable } from "../domain/method-rules.js"
import type { Clock } from "../ports/clock.js"
import type { Connection, RequestSender, Sent } from "../ports/connection.js"
import type {
  FollowHeard,
  FollowLink,
  FollowTiming,
  LinkHeard,
} from "../ports/follow-link.js"
import { CallFailed, Refusal } from "./call-errors.js"
import { following, type FollowOptions, type Following } from "./following.js"

export type FollowChanged = {
  readonly followId: string
  readonly place?: string
  readonly whole?: boolean
  readonly more?: boolean
  readonly change?: unknown
}

export type FollowEnded = {
  readonly followId: string
  readonly again: boolean
  readonly refusal?: { readonly code: string; readonly details?: unknown }
}

export type FollowWords = {
  readonly changed: string
  readonly ended: string
  readonly stop: string
}

export type FollowsParts = {
  readonly connection: Connection
  readonly clock: Clock
  readonly chance: () => number
  readonly rules: MethodTable
  readonly sharedRefusals: readonly string[]
  readonly answerWithinMs: number
  readonly words: FollowWords
  readonly readChanged: (payload: unknown) => FollowChanged
  readonly readEnded: (payload: unknown) => FollowEnded
}

export type FollowCall<Change> = {
  readonly method: string
  readonly params: object
  readonly read: (change: unknown) => Change
}

export interface Follower {
  follow<Change>(call: FollowCall<Change>, options?: FollowOptions): Following<Change>
}

type Open = {
  readonly id: string
  readonly sender: RequestSender
  changed(told: FollowChanged): void
  ended(told: FollowEnded): void
  unreadable(error: unknown): void
}

export class ConnectionFollows implements Follower {
  private readonly open = new Map<string, Open>()
  private readonly timing: FollowTiming
  private opens = 0

  constructor(private readonly parts: FollowsParts) {
    const { connection, words, clock, chance } = parts
    this.timing = { after: (ms, run) => clock.after(ms, run), chance }
    connection.onEvent(words.changed, (payload) =>
      this.hear(payload, parts.readChanged, (open, told) => open.changed(told)),
    )
    connection.onEvent(words.ended, (payload) =>
      this.hear(payload, parts.readEnded, (open, told) => open.ended(told)),
    )
  }

  follow<Change>(call: FollowCall<Change>, options?: FollowOptions): Following<Change> {
    return following(this.link(call), this.timing, options)
  }

  link<Change>(call: FollowCall<Change>): FollowLink<Change, unknown> {
    return new Link(this.parts, call, {
      name: () => `f${(this.opens += 1)}`,
      add: (open) => this.open.set(open.id, open),
      drop: (open) => this.open.delete(open.id),
    })
  }

  private hear<Told>(
    payload: unknown,
    read: (payload: unknown) => Told,
    say: (open: Open, told: Told) => void,
  ): void {
    const open = this.open.get(followIdOf(payload) ?? "")
    if (!open) return
    let told: Told
    try {
      told = read(payload)
    } catch (error) {
      return open.unreadable(error)
    }
    say(open, told)
  }
}

function followIdOf(payload: unknown): string | undefined {
  if (typeof payload !== "object" || payload === null) return undefined
  const { followId } = payload as { readonly followId?: unknown }
  return typeof followId === "string" ? followId : undefined
}

type Opens = {
  name(): string
  add(open: Open): void
  drop(open: Open): void
}

class Link<Change> implements FollowLink<Change, unknown> {
  private readonly served = new Map<number, Serving<Change>>()

  constructor(
    private readonly parts: FollowsParts,
    private readonly call: FollowCall<Change>,
    private readonly opens: Opens,
  ) {}

  watch(heard: LinkHeard<unknown>): () => void {
    let up: RequestSender | undefined
    let over = false
    const look = () => {
      if (over) return
      const link = this.parts.connection.look()
      if (link.status === "closed") {
        over = true
        this.dropAll()
        return heard.gone(new CallFailed(this.call.method, "not_connected", "no"))
      }
      const now = link.status === "connected" ? link.sender : undefined
      if (now === up) return
      if (up) {
        this.dropAll()
        heard.connected(false)
      }
      up = now
      if (now) heard.connected(true)
    }
    const stop = this.parts.connection.onChange(look)
    look()
    return () => {
      over = true
      stop()
    }
  }

  open(open: number, after: string | undefined, heard: FollowHeard<Change, unknown>) {
    const link = this.parts.connection.look()
    if (link.status !== "connected") return heard.unanswered()
    const serving: Serving<Change> = new Serving(
      this.parts,
      this.call,
      link.sender,
      this.opens.name(),
      heard,
      () => {
        this.served.delete(open)
        this.opens.drop(serving)
      },
    )
    this.served.set(open, serving)
    this.opens.add(serving)
    serving.ask(after)
  }

  stop(open: number): void {
    this.served.get(open)?.stop()
  }

  private dropAll(): void {
    for (const serving of [...this.served.values()]) serving.release()
  }
}

class Serving<Change> implements Open {
  private over = false
  private sent: Sent | undefined
  private stopTimer = () => {}

  constructor(
    private readonly parts: FollowsParts,
    private readonly call: FollowCall<Change>,
    readonly sender: RequestSender,
    readonly id: string,
    private readonly heard: FollowHeard<Change, unknown>,
    private readonly dropped: () => void,
  ) {}

  ask(after: string | undefined): void {
    const { clock, answerWithinMs } = this.parts
    this.stopTimer = clock.after(answerWithinMs, () => {
      this.stop()
      this.heard.unanswered()
    })
    const params = { ...this.call.params, followId: this.id, ...(after && { after }) }
    let sent: Sent
    try {
      sent = this.sender.send(this.call.method, params, (news) => {
        this.stopTimer()
        if (news.type === "refused") {
          const { code, message, details, runId } = news.error
          this.refuse(this.refusal(code, { message, details, runId, cause: news.error }))
        } else if (news.type === "not_sent" && news.reason === "too_large") {
          const { method } = this.call
          this.refuse(new CallFailed(method, "too_large", "no", { cause: news.error }))
        } else if (news.type === "not_sent") {
          this.release()
          this.heard.unanswered()
        }
      })
    } catch (error) {
      this.release()
      throw error
    }
    if (this.over) sent.forget()
    else this.sent = sent
  }

  changed({ place, whole, more, change }: FollowChanged): void {
    let read: Change | undefined
    try {
      read = change === undefined ? undefined : this.call.read(change)
    } catch (error) {
      return this.unreadable(error)
    }
    this.heard.part({
      ...(place !== undefined && { place }),
      ...(whole !== undefined && { whole }),
      ...(more !== undefined && { more }),
      ...(read !== undefined && { change: read }),
    })
  }

  ended({ again, refusal }: FollowEnded): void {
    if (!again)
      return this.refuse(
        this.refusal(refusal?.code ?? "", {
          message: `${this.call.method} ended: ${refusal?.code ?? "without a reason"}`,
          details: refusal?.details,
        }),
      )
    this.release()
    this.heard.ended({ again: true, ...(refusal && { code: refusal.code }) })
  }

  unreadable(error: unknown): void {
    this.stop()
    this.heard.ended({ again: false, refusal: error })
  }

  stop(): void {
    if (this.over) return
    this.release()
    this.sender.send(this.parts.words.stop, { followId: this.id }, () => {})
  }

  release(): void {
    if (this.over) return
    this.over = true
    this.stopTimer()
    this.sent?.forget()
    this.dropped()
  }

  private refuse(refusal: unknown): void {
    this.release()
    this.heard.ended({ again: false, refusal })
  }

  private refusal(
    code: string,
    facts: { message: string; details?: unknown; runId?: string; cause?: unknown },
  ): Refusal {
    const { rules, sharedRefusals } = this.parts
    const { method } = this.call
    const listed = listsCode(methodRules(rules, method), sharedRefusals, code)
    return new Refusal(method, code, "no", { ...facts, listed })
  }
}
