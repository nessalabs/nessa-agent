import { NessaConnectionClosedError, NessaRpcError } from "@nessa/client/internal"
import { attemptFailure } from "./dev-session"

export function isAuthenticationFailure(error: unknown): boolean {
  if (error instanceof NessaRpcError) return error.code === "not_signed_in"
  return (
    error instanceof NessaConnectionClosedError &&
    [
      "authentication_failed",
      "credential_revoked",
      "credential_expired",
      "authorization_lost",
    ].includes(error.closeReason)
  )
}

export function isSignedOut(error: unknown): boolean {
  return isAuthenticationFailure(attemptFailure(error))
}
