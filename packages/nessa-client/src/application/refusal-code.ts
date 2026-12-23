import { NessaRpcError } from "../ports/rpc-error.js"
import { Refusal } from "./call-errors.js"

function refusedBy(error: unknown): NessaRpcError | Refusal | undefined {
  for (let at = error; at instanceof Error; at = at.cause)
    if (at instanceof NessaRpcError || at instanceof Refusal) return at
  return undefined
}

export function refusalCode(error: unknown): string | undefined {
  return refusedBy(error)?.code
}

export function refusalDetails(error: unknown): unknown {
  return refusedBy(error)?.details
}

export function refusalAmong<Code extends string>(
  codes: Readonly<Record<string, Code>>,
): (error: unknown) => Code | undefined {
  const known = Object.values(codes)
  return (error) => {
    const code = refusalCode(error)
    return known.find((each) => each === code)
  }
}
