export type RetryPhase =
  "waiting" | "running" | "recovered" | "failed" | "stopped" | "unsent"

export interface RetryCaption {
  readonly phase: RetryPhase
  readonly tries: number
  readonly atMs?: number
  readonly errors: readonly string[]
  readonly resend?: string
}

export interface RetryAttempt {
  readonly turnId: string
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

export function retryChains<T extends RetryAttempt>(turns: readonly T[]): T[][] {
  const chains: T[][] = []
  const chainOf = new Map<string, T[]>()
  for (const turn of turns) {
    const found =
      turn.resumedFrom === undefined ? undefined : chainOf.get(turn.resumedFrom)
    const chain = found ?? []
    if (!found) chains.push(chain)
    chain.push(turn)
    chainOf.set(turn.turnId, chain)
  }
  return chains
}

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
    executions.push(...current.map((attempt) => attempt.turnId))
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
      other.some((attempt) => attempt.turnId === target),
    )
    if (!next) return undefined
    current = next
  }
}

export function saidUnderMessage(caption: RetryCaption | undefined): boolean {
  return caption?.phase === "failed" || caption?.phase === "unsent"
}

export function showsTerminal(chain: readonly RetryAttempt[]): boolean {
  return chain[chain.length - 1]?.retryOwed !== true
}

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
