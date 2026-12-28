import { createContext, useContext, type ReactNode } from "react"
import type { GithubFeedCalls, GithubFeedGateway } from "../adapters/github-feed-gateway"
import { safeHttpsUrl } from "../model/safe-https-url"

export type OpenExternalUrl = (url: string) => void

const defaultOpenUrl: OpenExternalUrl = (url) => {
  const safe = safeHttpsUrl(url)
  if (safe) window.open(safe, "_blank", "noopener,noreferrer")
}

export type ConnectedFeed = () => Promise<GithubFeedCalls>

interface GithubFeedContextValue {
  readonly gateway: GithubFeedGateway | ConnectedFeed | undefined
  readonly openUrl: OpenExternalUrl
}

export const GithubFeedContext = createContext<GithubFeedContextValue>({
  gateway: undefined,
  openUrl: defaultOpenUrl,
})

export function GithubFeedProvider({
  gateway,
  openUrl,
  children,
}: {
  gateway: GithubFeedGateway | ConnectedFeed | undefined
  openUrl?: OpenExternalUrl
  children: ReactNode
}) {
  const safeOpen: OpenExternalUrl = (url) => {
    const safe = safeHttpsUrl(url)
    if (!safe) return
    if (openUrl) openUrl(safe)
    else defaultOpenUrl(safe)
  }
  return (
    <GithubFeedContext.Provider value={{ gateway, openUrl: safeOpen }}>
      {children}
    </GithubFeedContext.Provider>
  )
}

export function useGithubOpenUrl(): OpenExternalUrl {
  return useContext(GithubFeedContext).openUrl
}
