import { createContext, type ReactNode } from "react"
import type { EnterpriseAdmin } from "../adapters/enterprise-admin"

export const EnterpriseAdminContext = createContext<EnterpriseAdmin | undefined>(
  undefined,
)

export function EnterpriseAdminProvider({
  admin,
  children,
}: {
  admin: EnterpriseAdmin | undefined
  children: ReactNode
}) {
  return (
    <EnterpriseAdminContext.Provider value={admin}>
      {children}
    </EnterpriseAdminContext.Provider>
  )
}
