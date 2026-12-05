import { createContext, useContext, type ReactNode } from "react"
import { LOCAL_GATEWAY_ID, parseQualifiedId, qualifyEntityId } from "../model/gateway-id"

/** Work a person can share with people and teams of the organization. */
export interface ShareableWork {
  readonly kind: "conversation" | "issue"
  readonly id: string
  /** What the dialog calls it: "Share <name>". */
  readonly name: string
}

type OpenSharing = (work: ShareableWork) => void

const SharePeople = createContext<OpenSharing | null>(null)

/**
 * Where a chat's or an issue's Share… opens the dialog that shares it with
 * people and teams (`shares/`). The window that composes the features gives
 * it; without it (no gateway, or teams off) the menus offer only a device.
 */
export function SharePeopleProvider({
  open,
  children,
}: {
  open: OpenSharing | null
  children: ReactNode
}) {
  return <SharePeople.Provider value={open}>{children}</SharePeople.Provider>
}

export function useSharePeople(): OpenSharing | null {
  return useContext(SharePeople)
}

/**
 * The gateway's own id for work the window names, when that work lives on
 * the window's own gateway, which is the one sharing talks to; undefined for
 * work on another gateway, which this window does not share.
 */
/** The window's own id for a chat on its local gateway: what `sharedHere` reads back. */
export function hereId(rawId: string): string {
  return qualifyEntityId(LOCAL_GATEWAY_ID, rawId)
}

export function sharedHere(id: string): string | undefined {
  const { gatewayId, rawId } = parseQualifiedId(id)
  return gatewayId === LOCAL_GATEWAY_ID ? rawId : undefined
}
