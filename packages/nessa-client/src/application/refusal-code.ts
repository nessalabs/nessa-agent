import { NessaRpcError } from "./rpc-error.js"

/**
 * The code a failed call was refused with, whichever error an API wrapped it in.
 * Typed errors name only the codes of their own family; `forbidden` and the
 * window's own refusals are on their cause.
 *
 * @param error - What a call rejected with.
 * @returns The code, or undefined when nothing refused it: a lost connection, an
 * answer of the wrong shape, or invalid arguments.
 */
export function refusalCode(error: unknown): string | undefined {
  for (let at = error; at instanceof Error; at = at.cause)
    if (at instanceof NessaRpcError) return at.code
  return undefined
}
