/**
 * A hosted organization gateway's sign-in, held where any remote gateway's
 * credential is held (`RemoteGatewayCredentialStore`): the identity
 * provider's tokens for that one gateway, written as one credential string.
 * Connecting with it signs in with a current ID token, refreshes the tokens
 * at the provider before they end, hands each new ID token to the session
 * with `session.refresh`, and writes the new tokens back.
 *
 * The tokens go only to the gateway they were issued for: the client's
 * credential source refuses any other address.
 */
import {
  HostedSignIn,
  NessaClient,
  type HostedTokens,
  type HostedTokenStore,
} from "@nessa/client"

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
    if (typeof tokens.idToken !== "string" || typeof tokens.expiresAt !== "number")
      return undefined
    return tokens as HostedTokens
  } catch {
    return undefined
  }
}

type ConnectOptions = Omit<
  Parameters<typeof NessaClient.connect>[0],
  "auth" | "credentialSource"
>

/**
 * Connect to a hosted gateway at `options.url` with `tokens`, keep the
 * session signed in, and `save` each refreshed credential (or `null` when
 * the provider ended the sign-in).
 */
export async function connectHosted(
  options: ConnectOptions & { url: string },
  tokens: HostedTokens,
  deps: {
    now: () => number
    save: (credential: string | null) => void
    connect?: typeof NessaClient.connect
  },
): Promise<NessaClient> {
  let held: HostedTokens | undefined = tokens
  const store: HostedTokenStore = {
    load: async () => held,
    save: async (_key, next) => {
      held = next
      deps.save(next ? hostedCredential(next) : null)
    },
  }
  const signIn = await HostedSignIn.forGateway(options.url, { now: deps.now, store })
  if (!signIn)
    throw new Error("This gateway no longer signs people in with an organization.")
  const client = await (deps.connect ?? NessaClient.connect.bind(NessaClient))({
    ...options,
    credentialSource: signIn.credentialSource(),
  })
  const stop = signIn.keepFresh(client.auth)
  client.onClose(() => stop())
  return client
}
