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

export class NessaComputeError extends Error {
  readonly refusal: ComputeRefusalCode | undefined

  constructor(
    readonly method: string,
    cause: unknown,
  ) {
    const refusal = refusalOf(cause)
    super(
      refusal
        ? `${method} was refused (${refusal}): ${(cause as Error).message}`
        : `${method} failed`,
      { cause },
    )
    this.refusal = refusal
    this.name = "NessaComputeError"
  }
}
