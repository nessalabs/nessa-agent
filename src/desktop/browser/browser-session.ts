import { browserProfile, type ProfileAnswer, type ProfileQuery } from "../../host/window"

export interface BrowserSurfaceApi {
  close(): Promise<void>
  reopen(): Promise<void>
}

const surfaces = new Set<BrowserSurfaceApi>()

export function registerBrowserSurface(api: BrowserSurfaceApi): () => void {
  surfaces.add(api)
  return () => {
    surfaces.delete(api)
  }
}

export async function signOutOfAllSites(
  ask: (query: ProfileQuery) => Promise<ProfileAnswer> = browserProfile,
): Promise<ProfileAnswer> {
  const open = [...surfaces]
  await Promise.all(open.map((api) => api.close()))
  let answer = await ask({ kind: "signOut" })
  if (answer.kind === "refused" && answer.code === "views-open") {
    await Promise.all(open.map((api) => api.close()))
    answer = await ask({ kind: "signOut" })
  }
  if (answer.kind === "wiped") {
    await Promise.all(open.map((api) => api.reopen()))
  }
  return answer
}
