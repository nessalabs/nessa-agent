import { ComputeErrorCode } from "../generated/product.js"
import { NessaRpcError } from "../ports/rpc-error.js"
import { refusalDetails } from "./refusal-code.js"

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

export function computeReason(cause: unknown): string | undefined {
  const details = refusalDetails(cause)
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
    const reason = computeReason(cause)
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
