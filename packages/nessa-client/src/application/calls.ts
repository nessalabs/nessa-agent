import {
  listsCode,
  methodRules,
  type MethodRules,
  type MethodTable,
} from "../domain/method-rules.js"
import {
  MAX_SENDS,
  newCall,
  stepCall,
  type CallEnding,
  type CallEvent,
  type CallState,
} from "../domain/model/call.js"
import type { Clock } from "../ports/clock.js"
import type {
  Connection,
  Peer,
  RequestSender,
  SendNews,
  Sent,
} from "../ports/connection.js"
import type { NessaRpcError } from "../ports/rpc-error.js"
import type { Ids } from "../ports/ids.js"
import type {
  CallOptions,
  OptionsOf,
  ParamsOf,
  Requester,
  ResultOf,
} from "../ports/requester.js"
import { CallFailed, Refusal } from "./call-errors.js"
import { longestTimerMs } from "../domain/longest-timer.js"

export type CallParts = {
  readonly connection: Connection
  readonly clock: Clock
  readonly ids: Pick<Ids, "requestId">
  readonly rules: MethodTable
  readonly sharedRefusals: readonly string[]
  readonly timeoutMs: number
  readonly longestWait: (method: string, params: unknown) => number | undefined
  readonly readAnswer: (method: string, payload: unknown, sent: unknown) => unknown
}

const samePeer = (first: Peer, now: Peer) =>
  first.gatewayId === now.gatewayId &&
  first.organizationId === now.organizationId &&
  first.principalId === now.principalId

const asSent = (params: unknown): unknown => JSON.parse(JSON.stringify(params))

function timeLimit(ms: number): number {
  if (!(ms > 0)) throw new RangeError("timeoutMs must be more than 0 milliseconds")
  return Math.min(ms, longestTimerMs)
}

export class Calls<Methods> implements Requester<Methods> {
  constructor(private readonly parts: CallParts) {}

  request<M extends keyof Methods & string>(
    method: M,
    params: ParamsOf<Methods, M>,
    options?: OptionsOf<Methods, M>,
  ): Promise<ResultOf<Methods, M>> {
    return new Promise<unknown>((resolve, reject) => {
      new Call(this.parts, method, params, options ?? {}, resolve, reject).begin()
    }) as Promise<ResultOf<Methods, M>>
  }
}

type Facts = {
  sender?: RequestSender
  cause?: unknown
  answer?: unknown
  refusal?: NessaRpcError
}

class Call {
  private state: CallState<Peer>
  private readonly rules: MethodRules
  private readonly params: unknown
  private readonly signal: AbortSignal | undefined
  private readonly timeoutMs: number
  private sent: Sent | undefined
  private runId: string | undefined
  private cause: unknown
  private stopTimer = () => {}
  private stopWatching = () => {}

  constructor(
    private readonly parts: CallParts,
    private readonly method: string,
    params: unknown,
    options: CallOptions,
    private readonly resolve: (answer: unknown) => void,
    private readonly reject: (error: unknown) => void,
  ) {
    this.rules = methodRules(parts.rules, method)
    const asked = this.rules.requestId
      ? { ...(params as object), requestId: options.requestId ?? parts.ids.requestId() }
      : { ...(params as object) }
    this.params = this.rules.repeat === "once" ? asked : asSent(asked)
    this.signal = options.signal
    this.timeoutMs = timeLimit(
      options.timeoutMs ??
        Math.max(parts.timeoutMs, parts.longestWait(method, params) ?? 0),
    )
    this.state = newCall({
      changes: this.rules.changes,
      repeat: this.rules.repeat,
      maxSends: MAX_SENDS,
    })
  }

  begin(): void {
    if (this.signal?.aborted) return this.cancel()
    this.signal?.addEventListener("abort", this.cancel, { once: true })
    this.stopTimer = this.parts.clock.after(this.timeoutMs, () =>
      this.take({ type: "timed_out" }),
    )
    this.look()
  }

  private readonly cancel = () =>
    this.take({ type: "cancelled" }, { cause: this.signal?.reason })

  private readonly look = () => {
    const link = this.parts.connection.look()
    if (link.status === "connected")
      this.take({ type: "connected", peer: link.peer }, { sender: link.sender })
    else this.take({ type: link.status })
  }

  private take(event: CallEvent<Peer>, facts: Facts = {}): void {
    const next = stepCall(this.state, event, samePeer)
    if (next === this.state) return
    this.state = next
    if (facts.cause !== undefined) this.cause = facts.cause
    if (next.phase === "ended") this.end(next.ending, facts)
    else if (next.phase === "waiting") this.watch()
    else if (next.phase === "sent" && facts.sender) this.send(facts.sender, next.sends)
  }

  private watch(): void {
    this.sent = undefined
    this.stopWatching = this.parts.connection.onChange(this.look)
    this.look()
  }

  private send(sender: RequestSender, send: number): void {
    this.stopWatching()
    let sent: Sent
    try {
      sent = sender.send(
        this.method,
        this.params,
        (news) => this.hear(news, send),
        this.atLeastMs(),
      )
    } catch (cause) {
      this.release()
      this.reject(cause)
      return
    }
    if (this.state.phase !== "sent" || this.state.sends !== send) return sent.forget()
    this.sent = sent
    this.runId = sent.runId
  }

  private atLeastMs(): number | undefined {
    return this.timeoutMs > this.parts.timeoutMs ? Math.ceil(this.timeoutMs) : undefined
  }

  private hear(news: SendNews, send: number): void {
    switch (news.type) {
      case "answered":
        return this.read(news.payload, send)
      case "refused":
        return this.take(
          { type: "refused", send, applied: news.error.applied },
          { cause: news.error, refusal: news.error },
        )
      case "lost":
        return this.take({ type: "lost", send }, { cause: news.error })
      case "not_sent":
        return this.take(
          { type: "not_sent", send, reason: news.reason },
          { cause: news.error },
        )
    }
  }

  private read(payload: unknown, send: number): void {
    let answer: unknown
    try {
      answer = this.parts.readAnswer(this.method, payload, this.params)
    } catch (cause) {
      return this.take({ type: "unreadable", send }, { cause })
    }
    this.take({ type: "answered", send }, { answer })
  }

  private end(ending: CallEnding, facts: Facts): void {
    this.release()
    if (ending.kind === "answered") return this.resolve(facts.answer)
    if (ending.kind === "refused" && facts.refusal)
      return this.reject(this.refused(facts.refusal, ending))
    if (ending.kind === "failed")
      this.reject(
        new CallFailed(this.method, ending.reason, ending.applied, {
          runId: this.runId,
          cause: this.cause,
        }),
      )
  }

  private refused(
    error: NessaRpcError,
    { applied, repeated }: Extract<CallEnding, { kind: "refused" }>,
  ): Refusal {
    return new Refusal(this.method, error.code, applied, {
      message: error.message,
      listed: listsCode(this.rules, this.parts.sharedRefusals, error.code),
      repeated,
      details: error.details,
      runId: error.runId,
      cause: error,
    })
  }

  private release(): void {
    this.stopTimer()
    this.stopWatching()
    this.signal?.removeEventListener("abort", this.cancel)
    this.sent?.forget()
    this.sent = undefined
  }
}
