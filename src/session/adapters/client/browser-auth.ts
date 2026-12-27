import {
  isLoopbackWebSocketUrl,
  NessaRpcError,
  type Stage,
  type SurfaceKind,
  type connectWindow,
} from "@nessa/client/internal"
import { connectDevSession, type EstablishedDevSession } from "./dev-session"
const pendingKey = "nessa.browser.logout-pending"
type StoragePort = Pick<Storage, "getItem" | "setItem" | "removeItem">

export function createBrowserAuth(request: typeof fetch, storage: StoragePort) {
  let logoutPending = false
  function rememberLogout(pending: boolean) {
    logoutPending = pending
    try {
      if (pending) storage.setItem(pendingKey, "1")
      else storage.removeItem(pendingKey)
    } catch (ignored) {
      void ignored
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
        throw new NessaRpcError("busy", "Cannot restore sign-in right now. Please retry.")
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

export async function connectBrowserSession(deps: {
  auth: { restore(): Promise<boolean> }
  stage: Stage
  clientId: string
  pageUrl: string
  surfaceKind?: SurfaceKind
  connect?: typeof connectWindow
}): Promise<EstablishedDevSession> {
  if (!(await deps.auth.restore()))
    throw new NessaRpcError("not_signed_in", "Please sign in again.")
  return connectDevSession({
    connect: deps.connect,
    stage: deps.stage,
    clientId: deps.clientId,
    surfaceKind: deps.surfaceKind,
    browserUrl: browserSessionUrl(deps.pageUrl),
  })
}
