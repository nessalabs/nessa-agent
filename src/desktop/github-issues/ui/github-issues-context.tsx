import { createContext, useContext, type ReactNode } from "react"
import type { GithubFeedGateway } from "../adapters/github-feed-gateway"
import { safeHttpsUrl } from "../model/github-issues-model"

export type OpenExternalUrl = (url: string) => void

const defaultOpenUrl: OpenExternalUrl = (url) => {
  const safe = safeHttpsUrl(url)
  if (safe) window.open(safe, "_blank", "noopener,noreferrer")
}

interface GithubFeedContextValue {
  readonly gateway: GithubFeedGateway | undefined
  readonly openUrl: OpenExternalUrl
}

const GithubFeedContext = createContext<GithubFeedContextValue>({
  gateway: undefined,
  openUrl: defaultOpenUrl,
})

export function GithubFeedProvider({
  gateway,
  openUrl,
  children,
}: {
  gateway: GithubFeedGateway | undefined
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

export function useGithubFeedGateway(): GithubFeedGateway | undefined {
  return useContext(GithubFeedContext).gateway
}

export function useGithubOpenUrl(): OpenExternalUrl {
  return useContext(GithubFeedContext).openUrl
}
