/**
 * A hosted organization gateway's sign-in, held where any remote gateway's
 * credential is held (`RemoteGatewayCredentialStore`): the identity
 * provider's tokens for that one gateway, written as one credential string.
 * Connecting with it signs in with a current ID token, refreshes the tokens
 * at the provider before they end, hands each new ID token to the session
 * with `connection.refresh`, and writes the new tokens back.
 *
 * The tokens go only to the gateway they were issued for: the client's
 * credential source refuses any other address.
 */
import type { HostedTokens } from "@nessa/client/internal"

const PREFIX = "nessa-hosted:"

/** The credential string that holds a hosted sign-in's tokens. */
export function hostedCredential(tokens: HostedTokens): string {
  return `${PREFIX}${JSON.stringify(tokens)}`
}

/** The tokens a hosted credential holds, or `undefined` for any other credential. */
export function hostedTokensOf(credential: string): HostedTokens | undefined {
  if (!credential.startsWith(PREFIX)) return undefined
  try {
    const tokens = JSON.parse(credential.slice(PREFIX.length)) as Partial<HostedTokens>
    if (typeof tokens.token !== "string" || typeof tokens.expiresAt !== "number")
      return undefined
    return tokens as HostedTokens
  } catch {
    return undefined
  }
}
