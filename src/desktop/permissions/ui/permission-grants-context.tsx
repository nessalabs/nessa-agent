import { createContext, useContext, type ReactNode } from "react"
import type { PermissionGrants } from "../model/grant-port"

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
