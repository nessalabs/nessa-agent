import { createContext, useContext, type ReactNode } from "react"
import { LOCAL_GATEWAY_ID, parseQualifiedId, qualifyEntityId } from "../model/gateway-id"

export interface ShareableWork {
  readonly kind: "session" | "issue"
  readonly id: string
  readonly name: string
}

type OpenSharing = (work: ShareableWork) => void

const SharePeople = createContext<OpenSharing | null>(null)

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

export function hereId(rawId: string): string {
  return qualifyEntityId(LOCAL_GATEWAY_ID, rawId)
}

export function sharedHere(id: string): string | undefined {
  const { gatewayId, rawId } = parseQualifiedId(id)
  return gatewayId === LOCAL_GATEWAY_ID ? rawId : undefined
}
