import { createContext, useCallback, useContext, useMemo, type ReactNode } from "react"
import type { GithubFeedCalls, GithubFeedGateway } from "../adapters/github-feed-gateway"
import type { GuideWriter } from "../adapters/store/guide-writer"
import { safeHttpsUrl } from "../model/safe-https-url"

export type OpenExternalUrl = (url: string) => void

const defaultOpenUrl: OpenExternalUrl = (url) => {
  const safe = safeHttpsUrl(url)
  if (safe) window.open(safe, "_blank", "noopener,noreferrer")
}

export type ConnectedFeed = () => Promise<GithubFeedCalls>

interface GithubFeedContextValue {
  readonly gateway: GithubFeedGateway | ConnectedFeed | undefined
  readonly guides?: GuideWriter
  readonly openUrl: OpenExternalUrl
}

export const GithubFeedContext = createContext<GithubFeedContextValue>({
  gateway: undefined,
  openUrl: defaultOpenUrl,
})

export function GithubFeedProvider({
  gateway,
  guides,
  openUrl,
  children,
}: {
  gateway: GithubFeedGateway | ConnectedFeed | undefined
  guides?: GuideWriter
  openUrl?: OpenExternalUrl
  children: ReactNode
}) {
  const safeOpen = useCallback<OpenExternalUrl>(
    (url) => {
      const safe = safeHttpsUrl(url)
      if (!safe) return
      if (openUrl) openUrl(safe)
      else defaultOpenUrl(safe)
    },
    [openUrl],
  )
  const value = useMemo(
    () => ({ gateway, guides, openUrl: safeOpen }),
    [gateway, guides, safeOpen],
  )
  return <GithubFeedContext.Provider value={value}>{children}</GithubFeedContext.Provider>
}

export function useGithubOpenUrl(): OpenExternalUrl {
  return useContext(GithubFeedContext).openUrl
}
