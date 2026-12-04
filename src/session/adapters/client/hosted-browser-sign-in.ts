import { HostedSignIn, type HostedAuthorizationRequest } from "@nessa/client"

type StoragePort = Pick<Storage, "getItem" | "setItem" | "removeItem">

const pendingKey = "nessa.hosted.pending"
const triedKey = "nessa.hosted.tried"
/** A sign-in sent to the provider this recently is not sent again on its own. */
const RETRY_AFTER_MS = 30_000

/**
 * Sign a page in to the hosted organization gateway that serves it
 * (`docs/state/services/auth/auth-hosted-sign-in.md`): send the person to
 * the gateway's identity provider, and when they come back exchange the
 * code and hand the ID token to `/browser/login`, which sets this origin's
 * cookie. The cookie's session ends with the token; while the page is open
 * the tokens stay in memory and a fresh ID token signs the page in again
 * before then. Storage holds only the request the person is away on (its
 * state and PKCE verifier), never a token.
 */
export function createHostedBrowserSignIn(deps: {
  fetch: typeof fetch
  now: () => number
  storage: StoragePort
  /** The page's own URL now. */
  pageUrl: () => string
  /** Change the address without loading a page. */
  replace: (url: string) => void
  /** Go to another page. */
  navigate: (url: string) => void
  /** `/browser/login` with an ID token. */
  login: (idToken: string) => Promise<void>
}) {
  let signIn: Promise<HostedSignIn | undefined> | undefined
  let stopFresh: (() => void) | undefined
  const origin = () => new URL(deps.pageUrl()).origin
  const redirectUri = () => `${origin()}/?gateway`
  const read = (key: string) => {
    try {
      return deps.storage.getItem(key)
    } catch {
      return null
    }
  }
  const write = (key: string, value: string | undefined) => {
    try {
      if (value === undefined) deps.storage.removeItem(key)
      else deps.storage.setItem(key, value)
    } catch {
      /* Without storage the person signs in again after the redirect. */
    }
  }
  // Kept once answered: a gateway's sign-in, or `undefined` when it is not
  // hosted. An unreachable gateway is not an answer, so it is asked again.
  const hosted = async (): Promise<HostedSignIn | undefined> => {
    signIn ??= HostedSignIn.forGateway(origin(), {
      now: deps.now,
      fetch: (input, init) => deps.fetch(input, init),
    })
    try {
      return await signIn
    } catch {
      signIn = undefined
      return undefined
    }
  }

  const keepFresh = (gateway: HostedSignIn) => {
    stopFresh?.()
    stopFresh = gateway.keepFresh({ refresh: deps.login })
  }

  return {
    /**
     * When the page is the provider's redirect back, finish the sign-in:
     * exchange the code, sign this origin in with the ID token and keep it
     * signed in. Answers whether the page came back from the provider.
     */
    async finish(): Promise<boolean> {
      const page = new URL(deps.pageUrl())
      if (!page.searchParams.has("state")) return false
      const saved = read(pendingKey)
      write(pendingKey, undefined)
      const back = page.href
      page.search = "?gateway"
      deps.replace(`${page.pathname}${page.search}`)
      // One more ask if the gateway did not answer: the code in hand is
      // lost with the page.
      const gateway = (await hosted()) ?? (await hosted())
      if (!gateway || !saved) return true
      try {
        const tokens = await gateway.complete(
          JSON.parse(saved) as HostedAuthorizationRequest,
          back,
        )
        await deps.login(tokens.idToken)
        write(triedKey, undefined)
        keepFresh(gateway)
      } catch {
        // Refused or unreachable: the window says it is not signed in.
      }
      return true
    },
    /**
     * Send the person to the provider when this gateway is hosted. Answers
     * false (and goes nowhere) for a gateway that is not, or when a sign-in
     * was sent there moments ago, so a provider that keeps refusing does not
     * loop the page.
     */
    async start(): Promise<boolean> {
      const gateway = await hosted()
      if (!gateway) return false
      const tried = Number(read(triedKey) ?? 0)
      if (deps.now() - tried < RETRY_AFTER_MS) return false
      const { url, request } = await gateway.authorization(redirectUri())
      write(pendingKey, JSON.stringify(request))
      write(triedKey, String(deps.now()))
      deps.navigate(url)
      return true
    },
    dispose() {
      stopFresh?.()
    },
  }
}
