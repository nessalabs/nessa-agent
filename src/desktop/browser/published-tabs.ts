import { useSyncExternalStore } from "react"

/** A tab as the window last told the host it may show an agent. */
export interface PublishedTab {
  readonly id: string
  readonly title: string
  readonly url: string
  readonly private: boolean
}

let scopes = new Map<string, readonly PublishedTab[]>()
const listeners = new Set<() => void>()

/**
 * Note what the window publishes for `scope`, at the one place it publishes,
 * so a browser card shows the tabs the agent itself would be shown.
 */
export function notePublishedTabs(scope: string, tabs: readonly PublishedTab[]): void {
  const next = new Map(scopes)
  if (tabs.length === 0) next.delete(scope)
  else next.set(scope, tabs)
  scopes = next
  for (const listener of listeners) listener()
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener)
  return () => {
    listeners.delete(listener)
  }
}

function snapshot(): ReadonlyMap<string, readonly PublishedTab[]> {
  return scopes
}

export function hostOf(url: string): string | null {
  return URL.canParse(url) ? new URL(url).hostname : null
}

export function findPublishedTab(
  published: ReadonlyMap<string, readonly PublishedTab[]>,
  id: string,
): PublishedTab | undefined {
  for (const tabs of published.values()) {
    const found = tabs.find((tab) => tab.id === id)
    if (found) return found
  }
  return undefined
}

/** The published tabs on `sites`, never a private one, once each. */
export function publishedOnSites(
  published: ReadonlyMap<string, readonly PublishedTab[]>,
  sites: readonly string[],
): readonly PublishedTab[] {
  const seen = new Set<string>()
  const found: PublishedTab[] = []
  for (const tabs of published.values())
    for (const tab of tabs) {
      const host = hostOf(tab.url)
      if (tab.private || !host || !sites.includes(host) || seen.has(tab.id)) continue
      seen.add(tab.id)
      found.push(tab)
    }
  return found
}

export function usePublishedTabs(): ReadonlyMap<string, readonly PublishedTab[]> {
  return useSyncExternalStore(subscribe, snapshot, snapshot)
}
