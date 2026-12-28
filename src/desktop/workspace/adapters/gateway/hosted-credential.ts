import type { HostedTokens } from "@nessa/client/internal"

const PREFIX = "nessa-hosted:"

export function hostedCredential(tokens: HostedTokens): string {
  return `${PREFIX}${JSON.stringify(tokens)}`
}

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
