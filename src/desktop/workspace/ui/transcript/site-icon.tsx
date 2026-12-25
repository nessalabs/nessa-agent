import { createContext, useContext, type ReactNode } from "react"

export type SiteIcon = (props: { href: string; fallback: ReactNode }) => ReactNode

const SiteIconContext = createContext<SiteIcon | null>(null)

export function SiteIconProvider({
  render,
  children,
}: {
  render: SiteIcon
  children: ReactNode
}) {
  return <SiteIconContext.Provider value={render}>{children}</SiteIconContext.Provider>
}

/** The composed renderer, or none: then only the fallback is drawn and nothing is fetched. */
export function useSiteIcon(): SiteIcon | null {
  return useContext(SiteIconContext)
}
