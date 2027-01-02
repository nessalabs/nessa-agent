import { browserProfile, type ProfileAnswer, type ProfileQuery } from "../../host/window"
import type { LeftPages } from "./left-pages"

export interface BrowserSurfaceApi {
  close(): Promise<void>
  reopen(): Promise<void>
}

export interface BrowserSession {
  register(api: BrowserSurfaceApi): () => void
  signOutAll(
    ask?: (query: ProfileQuery) => Promise<ProfileAnswer>,
  ): Promise<ProfileAnswer>
}

export function signedOut(answer: ProfileAnswer): boolean {
  return (
    answer.kind === "wiped" ||
    (answer.kind === "refused" && answer.code === "history-stays")
  )
}

export function createBrowserSession(left: LeftPages): BrowserSession {
  const surfaces = new Set<BrowserSurfaceApi>()

  return {
    register(api: BrowserSurfaceApi): () => void {
      surfaces.add(api)
      return () => {
        surfaces.delete(api)
      }
    },
    async signOutAll(
      ask: (query: ProfileQuery) => Promise<ProfileAnswer> = browserProfile,
    ): Promise<ProfileAnswer> {
      const open = [...surfaces]
      await Promise.all(open.map((api) => api.close()))
      left.clear()
      let answer = await ask({ kind: "signOut" })
      if (answer.kind === "refused" && answer.code === "views-open") {
        await Promise.all(open.map((api) => api.close()))
        left.clear()
        answer = await ask({ kind: "signOut" })
      }
      if (signedOut(answer)) {
        await Promise.all(open.map((api) => api.reopen()))
      }
      return answer
    },
  }
}
