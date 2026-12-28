import {
  HostedSignIn,
  type HostedTokenStore,
  connectWindow,
  type WindowClient,
} from "@nessa/client/internal"
import { hostedCredential, hostedTokensOf } from "./hosted-credential"

type ConnectOptions = Omit<
  Parameters<typeof connectWindow>[0],
  "auth" | "credentialSource"
>

export async function connectHosted(
  options: ConnectOptions & { url: string },
  deps: {
    now: () => number
    load: () => string | undefined
    save: (credential: string | null) => void
    connect?: typeof connectWindow
    fetch?: (input: string, init?: RequestInit) => Promise<Response>
  },
): Promise<WindowClient> {
  const store: HostedTokenStore = {
    load: async () => {
      const credential = deps.load()
      return credential === undefined ? undefined : hostedTokensOf(credential)
    },
    save: async (_key, next) => {
      deps.save(next ? hostedCredential(next) : null)
    },
  }
  const signIn = await HostedSignIn.forGateway(options.url, {
    now: deps.now,
    store,
    ...(deps.fetch && { fetch: deps.fetch }),
  })
  if (!signIn)
    throw new Error("This gateway no longer signs people in with an organization.")
  const client = await (deps.connect ?? connectWindow)({
    ...options,
    credentialSource: signIn.credentialSource(),
  })
  const stop = signIn.keepFresh(client.connection)
  client.onClose(() => stop())
  return client
}
