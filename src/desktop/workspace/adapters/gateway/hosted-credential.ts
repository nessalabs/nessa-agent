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
