import { ComputeErrorCode } from "../generated/product.js"
import { NessaRpcError } from "../ports/rpc-error.js"

export const ComputeRefusalCode = {
  ...ComputeErrorCode,
  Forbidden: "forbidden",
  Unauthorized: "unauthorized",
  InvalidRequest: "invalid_request",
  ResponseTooLarge: "response_too_large",
  TemporarilyUnavailable: "temporarily_unavailable",
} as const

export type ComputeRefusalCode =
  (typeof ComputeRefusalCode)[keyof typeof ComputeRefusalCode]

const codes = new Set<string>(Object.values(ComputeRefusalCode))

function refusalOf(cause: unknown): ComputeRefusalCode | undefined {
  return cause instanceof NessaRpcError && codes.has(cause.code)
    ? (cause.code as ComputeRefusalCode)
    : undefined
}

function reasonOf(cause: unknown): string | undefined {
  const details = cause instanceof NessaRpcError ? cause.details : undefined
  if (typeof details !== "object" || details === null || !("reason" in details)) return
  return typeof details.reason === "string" && details.reason ? details.reason : undefined
}

export class NessaComputeError extends Error {
  readonly refusal: ComputeRefusalCode | undefined
  readonly reason: string | undefined

  constructor(
    readonly method: string,
    cause: unknown,
  ) {
    const refusal = refusalOf(cause)
    const reason = reasonOf(cause)
    super(
      refusal
        ? `${method} was refused (${refusal})${reason ? `: ${reason}` : ""}`
        : `${method} failed`,
      { cause },
    )
    this.refusal = refusal
    this.reason = reason
    this.name = "NessaComputeError"
  }
}
