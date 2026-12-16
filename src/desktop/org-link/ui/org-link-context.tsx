import { createContext, useContext, useEffect, type ReactNode } from "react"
import { useVisibilityPoll } from "../../../clock"
import { useFeature } from "../../app-mode"
import type { OrgLinkPorts } from "../application/link-mac"
import type { OfferKeeper } from "../application/offer-keeper"

export interface OrgLink {
  readonly ports: OrgLinkPorts
  readonly keeper: OfferKeeper
}

const OrgLinkContext = createContext<OrgLink | undefined>(undefined)

/** How often the window keeps its Mac's offers when nothing asked sooner. */
const KEEP_EVERY_MS = 30_000

/**
 * The window's one offer keeper (made with the window's dependencies, so a
 * share change anywhere asks it too), run while teams are on: when the
 * window opens, when it is focused, when the organizations it is signed in
 * to change, after the person links or unlinks, and every half minute
 * (shares change from other windows and clients too).
 */
export function OrgLinkProvider({
  orgLink: given,
  children,
}: {
  orgLink: OrgLink | undefined
  children: ReactNode
}) {
  const orgLink = useFeature("teams") ? given : undefined
  useEffect(() => {
    if (!orgLink) return
    const ask = () => orgLink.keeper.ask()
    ask()
    return orgLink.ports.onOrganizations(ask)
  }, [orgLink])
  useVisibilityPoll({
    enabled: Boolean(orgLink),
    intervalMs: KEEP_EVERY_MS,
    onPoll: () => orgLink?.keeper.ask(),
    refreshOnFocus: true,
    refreshOnVisible: true,
  })
  return <OrgLinkContext.Provider value={orgLink}>{children}</OrgLinkContext.Provider>
}

export function useOrgLink(): OrgLink | undefined {
  return useContext(OrgLinkContext)
}
