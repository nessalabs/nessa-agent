import { createContext, useContext, type ReactNode } from "react"
import type { Permission } from "../../../host"
import type { GrantPort } from "../model/grant-port"

export interface PermissionGrants {
  readonly grants: GrantPort
  readonly offered: readonly Permission[]
}

const PermissionGrantsContext = createContext<PermissionGrants | undefined>(undefined)

export function PermissionGrantsProvider({
  value,
  children,
}: {
  value: PermissionGrants | undefined
  children: ReactNode
}) {
  return (
    <PermissionGrantsContext.Provider value={value}>
      {children}
    </PermissionGrantsContext.Provider>
  )
}

export function usePermissionGrants(): PermissionGrants | undefined {
  return useContext(PermissionGrantsContext)
}
