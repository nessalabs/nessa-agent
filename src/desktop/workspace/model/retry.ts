/**
 * How one message the gateway sends again reads in the transcript: the turns
 * of a resume chain fold into the person's message once, with one caption
 * above it that says where the retries stand
 * (`docs/state/services/desktop/chat/retry-a-failed-turn.md`).
 *
 * The gateway owns every fact here: which turn carries on which
 * (`resumedFrom`), how many tries came before one (`resumeAttempt`), whether
 * an ended turn will be sent again (`retryOwed`), when (`retryAtMs`), and
 * whether it ended without its words ever reaching the agent (`notSent`).
 * This only reads the newest attempt of a chain, so a view that lists only
 * part of a chain still reads right.
 */

/** Where a chain's retries stand, as the caption says it. */
export type RetryPhase =
  "waiting" | "running" | "recovered" | "failed" | "stopped" | "unsent"

/** The caption over a message the gateway is sending, or sent, again. */
export interface RetryCaption {
  readonly phase: RetryPhase
  /**
   * `waiting`: the try the gateway will send next. `running`: the try now
   * running. Otherwise: how many tries were made.
   */
  readonly tries: number
  /** `waiting` only: when the next try is due, on this window's clock. */
  readonly atMs?: number
  /** Each different reason a try failed, once, oldest first. */
  readonly errors: readonly string[]
  readonly resend?: string
}

/** What the fold reads of one attempt in a chain. */
export interface RetryAttempt {
  readonly executionId: string
  readonly resumedFrom?: string
  readonly resumeAttempt?: number
  readonly status:
    | "queued"
    | "running"
    | "completed"
    | "cancelled"
    | "failed"
    | "injected"
    | "unresolved"
  readonly retryOwed?: boolean
  readonly notSent?: boolean
  readonly error?: string
}

/**
 * The turns in order, each chain gathered at its first listed attempt: a turn
 * that carries on one listed before it joins that turn's chain. A turn whose
 * predecessor is not listed (the view starts partway) starts its own.
 */
export function retryChains<T extends RetryAttempt>(turns: readonly T[]): T[][] {
  const chains: T[][] = []
  const chainOf = new Map<string, T[]>()
  for (const turn of turns) {
    const found =
      turn.resumedFrom === undefined ? undefined : chainOf.get(turn.resumedFrom)
    const chain = found ?? []
    if (!found) chains.push(chain)
    chain.push(turn)
    chainOf.set(turn.executionId, chain)
  }
  return chains
}

/**
 * Where one chain stands, or nothing for a first try that reached the agent,
 * did not fail and will not be sent again. A failure, retried or not, is `failed`: the window
 * says it once, under the person's message. `atMs` is the gateway's due
 * time already moved onto this window's clock.
 */
export function retryCaption(
  chain: readonly RetryAttempt[],
  atMs?: number,
): RetryCaption | undefined {
  const latest = chain[chain.length - 1]
  if (!latest) return undefined
  const errors = [
    ...new Set(
      chain.flatMap((attempt) =>
        attempt.status === "failed" && attempt.error?.trim() ? [attempt.error] : [],
      ),
    ),
  ]
  // The newest try's own number, not how many tries the view lists.
  const tries = (latest.resumeAttempt ?? 0) + 1
  if (latest.retryOwed === true)
    return {
      phase: "waiting",
      tries: tries + 1,
      ...(atMs === undefined ? {} : { atMs }),
      errors,
    }
  if (latest.notSent === true) return { phase: "unsent", tries, errors }
  if (latest.status === "failed") return { phase: "failed", tries, errors }
  if (tries === 1) return undefined
  switch (latest.status) {
    case "queued":
    case "running":
      return { phase: "running", tries, errors }
    case "completed":
    case "injected":
      return { phase: "recovered", tries, errors }
    case "cancelled":
    case "unresolved":
      return { phase: "stopped", tries, errors }
  }
}

export interface AnsweringTurns {
  readonly executions: readonly string[]
  readonly ended: boolean
}

export function answeringTurns<
  T extends RetryAttempt & { readonly steeringTarget?: string },
>(chains: readonly (readonly T[])[], chain: readonly T[]): AnsweringTurns | undefined {
  const executions: string[] = []
  const seen = new Set<readonly T[]>()
  let current = chain
  for (;;) {
    if (seen.has(current)) return undefined
    seen.add(current)
    executions.push(...current.map((attempt) => attempt.executionId))
    const newest = current[current.length - 1]
    if (!newest) return undefined
    if (newest.status !== "injected" || !newest.steeringTarget)
      return {
        executions,
        ended:
          newest.status !== "running" &&
          newest.status !== "queued" &&
          showsTerminal(current),
      }
    const target = newest.steeringTarget
    const next = chains.find((other) =>
      other.some((attempt) => attempt.executionId === target),
    )
    if (!next) return undefined
    current = next
  }
}

/** Whether the row under the person's message says how the chain ended. */
export function saidUnderMessage(caption: RetryCaption | undefined): boolean {
  return caption?.phase === "failed" || caption?.phase === "unsent"
}

/** Whether a chain's newest attempt shows how it ended: only once no retry waits. */
export function showsTerminal(chain: readonly RetryAttempt[]): boolean {
  return chain[chain.length - 1]?.retryOwed !== true
}

/** The words of a caption. `nowMs` is this window's clock. */
export function retryCaptionText(caption: RetryCaption, nowMs: number): string {
  switch (caption.phase) {
    case "waiting": {
      if (caption.atMs === undefined || caption.atMs <= nowMs)
        return `Retrying soon · try ${caption.tries}`
      const seconds = Math.ceil((caption.atMs - nowMs) / 1000)
      return `Retrying in ${waitText(seconds)} · try ${caption.tries}`
    }
    case "running":
      return `Retrying · try ${caption.tries}`
    case "recovered":
    case "stopped":
      return caption.tries === 2 ? "Retried 1 time" : `Retried ${caption.tries - 1} times`
    case "unsent":
      return "Not sent"
    case "failed":
      return caption.tries === 1 ? "Failed" : `Failed after ${caption.tries} tries`
  }
}

function waitText(seconds: number): string {
  if (seconds < 60) return `${seconds} s`
  return `${Math.ceil(seconds / 60)} min`
}
