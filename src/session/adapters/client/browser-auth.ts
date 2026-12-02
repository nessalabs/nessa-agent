import {
  isLoopbackWebSocketUrl,
  NessaRpcError,
  type NessaClient,
  type Stage,
  type SurfaceKind,
} from "@nessa/client"
import { connectDevSession, type EstablishedDevSession } from "./dev-session"
const pendingKey = "nessa.browser.logout-pending"
type StoragePort = Pick<Storage, "getItem" | "setItem" | "removeItem">

/** Same-origin browser API. Storage contains only logout intent, never credentials. */
export function createBrowserAuth(request: typeof fetch, storage: StoragePort) {
  let logoutPending = false
  function rememberLogout(pending: boolean) {
    logoutPending = pending
    try {
      if (pending) storage.setItem(pendingKey, "1")
      else storage.removeItem(pendingKey)
    } catch {
      /* Local teardown and server sign-out still work when storage is disabled. */
    }
  }
  function hasPendingLogout() {
    try {
      return logoutPending || Boolean(storage.getItem(pendingKey))
    } catch {
      return logoutPending
    }
  }
  async function send(path: string, body?: { token: string } | { code: string }) {
    return request(`/browser/${path}`, {
      method: "POST",
      credentials: "same-origin",
      signal: AbortSignal.timeout(10_000),
      headers: { "Content-Type": "application/json", "X-Nessa-Browser": "1" },
      ...(body === undefined ? {} : { body: JSON.stringify(body) }),
    })
  }
  async function logout() {
    rememberLogout(true)
    if (!(await send("logout")).ok)
      throw new Error("Server sign-out could not be confirmed. Please retry.")
    rememberLogout(false)
  }
  return {
    async restore() {
      try {
        if (hasPendingLogout()) {
          await logout()
          return false
        }
        const response = await send("check")
        if (response.status === 401) return false
        if (!response.ok) throw new Error("Session service unavailable")
        return true
      } catch {
        throw new NessaRpcError(
          "temporarily_unavailable",
          "Cannot restore sign-in right now. Please retry.",
        )
      }
    },
    async login(token: string) {
      const response = await send("login", { token: token.trim() })
      if (!response.ok)
        throw new Error(
          response.status === 401 ? "Access token was rejected." : "Unable to sign in.",
        )
      rememberLogout(false)
    },
    /**
     * Spends a one-time login code from `nessa service login-code`. The
     * gateway mints this browser's credential and sets its cookie; a code
     * that is spent, unknown or expired signs nothing in.
     */
    async claim(code: string) {
      const response = await send("claim", { code })
      if (!response.ok)
        throw new Error(
          response.status === 401
            ? "This sign-in link has expired."
            : "Unable to sign in.",
        )
      rememberLogout(false)
    },
    logout,
  }
}

/**
 * The socket a page signs in over: the page's own host at `/browser/session`,
 * over WSS, or over WS only where the SDK counts the host as this machine's
 * numeric loopback address, where the bytes never leave it.
 */
export function browserSessionUrl(pageUrl: string): string {
  const url = new URL(pageUrl)
  const socket = `${url.protocol === "https:" ? "wss:" : "ws:"}//${url.host}/browser/session`
  if (
    url.username ||
    url.password ||
    !["https:", "http:"].includes(url.protocol) ||
    (url.protocol === "http:" && !isLoopbackWebSocketUrl(socket))
  )
    throw new Error("Use HTTPS, or HTTP on 127.0.0.1, to sign in.")
  return socket
}

/**
 * The one-time login code a sign-in link carries in its fragment
 * (`#login=<code>`), taken out of the address at once so it is not kept in
 * history or shown again. A page opened without one answers `undefined`.
 * Whether the code is well formed is the gateway's to say when it is claimed.
 */
export function takeLoginCode(
  location: Pick<Location, "hash" | "pathname" | "search">,
  replace: (url: string) => void,
): string | undefined {
  const fragment = new URLSearchParams(location.hash.replace(/^#/, ""))
  const code = fragment.get("login")
  if (code === null) return undefined
  replace(`${location.pathname}${location.search}`)
  return code || undefined
}

/**
 * Connects a surface running in a browser, over the gateway session this
 * origin signed in to: the one way a browser surface connects, whichever it
 * is. An origin that is not signed in is refused as `unauthorized` before
 * anything is opened, as an expired session is.
 */
export async function connectBrowserSession(deps: {
  auth: { restore(): Promise<boolean> }
  stage: Stage
  clientId: string
  /** The page's own URL: the session is this origin's. */
  pageUrl: string
  surfaceKind?: SurfaceKind
  connect?: typeof NessaClient.connect
}): Promise<EstablishedDevSession> {
  if (!(await deps.auth.restore()))
    throw new NessaRpcError("unauthorized", "Please sign in again.")
  return connectDevSession({
    connect: deps.connect,
    stage: deps.stage,
    clientId: deps.clientId,
    surfaceKind: deps.surfaceKind,
    browserUrl: browserSessionUrl(deps.pageUrl),
  })
}
