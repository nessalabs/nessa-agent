import type { Applied, CallFailure } from "../domain/model/call.js"

export class Refusal<Code extends string = string> extends Error {
  readonly details: unknown
  readonly runId: string | undefined
  readonly listed: boolean
  readonly repeated: boolean

  constructor(
    readonly method: string,
    readonly code: Code,
    readonly applied: Applied,
    facts: {
      message: string
      listed: boolean
      repeated?: boolean
      details?: unknown
      runId?: string
      cause?: unknown
    },
  ) {
    super(facts.message, { cause: facts.cause })
    this.name = "Refusal"
    this.details = facts.details
    this.runId = facts.runId
    this.listed = facts.listed
    this.repeated = facts.repeated ?? false
  }
}

export class CallFailed extends Error {
  readonly runId: string | undefined

  constructor(
    readonly method: string,
    readonly reason: CallFailure,
    readonly applied: Applied,
    facts: { runId?: string; cause?: unknown } = {},
  ) {
    super(`${method} failed (${reason})`, { cause: facts.cause })
    this.name = "CallFailed"
    this.runId = facts.runId
  }
}

export type CodesOf<
  Methods,
  M extends keyof Methods,
  Shared extends string,
> = Methods[M] extends { errors: infer Codes extends string } ? Codes | Shared : string

export type RefusalTest<Methods, Shared extends string> = <
  M extends keyof Methods & string,
>(
  error: unknown,
  method: M,
) => error is Refusal<CodesOf<Methods, M, Shared>>

export function refusalTest<Methods, Shared extends string>(): RefusalTest<
  Methods,
  Shared
> {
  return <M extends keyof Methods & string>(
    error: unknown,
    method: M,
  ): error is Refusal<CodesOf<Methods, M, Shared>> =>
    error instanceof Refusal && error.method === method && error.listed
}

export const endedCall = (error: unknown): error is Refusal | CallFailed =>
  error instanceof Refusal || error instanceof CallFailed
