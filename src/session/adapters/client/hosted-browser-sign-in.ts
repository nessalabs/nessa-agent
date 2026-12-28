import { HostedSignIn, type HostedAuthorizationRequest } from "@nessa/client/internal"
import { returnedFromProvider } from "./hosted-browser-return"

type StoragePort = Pick<Storage, "getItem" | "setItem" | "removeItem">

const pendingKey = "nessa.hosted.pending"
const triedKey = "nessa.hosted.tried"
const RETRY_AFTER_MS = 30_000

export function createHostedBrowserSignIn(deps: {
  fetch: typeof fetch
  now: () => number
  storage: StoragePort
  pageUrl: () => string
  replace: (url: string) => void
  navigate: (url: string) => void
  login: (token: string) => Promise<void>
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
      return true
    } catch {
      return false
    }
  }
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
    stopFresh = gateway.keepFresh({
      refresh: ({ identityToken }) => deps.login(identityToken),
    })
  }

  return {
    async finish(): Promise<boolean> {
      if (!returnedFromProvider(deps.pageUrl())) return false
      const page = new URL(deps.pageUrl())
      const saved = read(pendingKey)
      write(pendingKey, undefined)
      const back = page.href
      page.search = "?gateway"
      deps.replace(`${page.pathname}${page.search}`)
      const gateway = (await hosted()) ?? (await hosted())
      if (!gateway || !saved) return true
      const signedIn = await gateway
        .complete(JSON.parse(saved) as HostedAuthorizationRequest, back)
        .then((tokens) => deps.login(tokens.token))
        .then(
          () => true,
          () => false,
        )
      if (!signedIn) return true
      write(triedKey, undefined)
      keepFresh(gateway)
      return true
    },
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
