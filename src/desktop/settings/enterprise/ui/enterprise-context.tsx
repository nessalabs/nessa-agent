import { createContext, type ReactNode } from "react"
import type { EnterpriseGateway } from "../adapters/enterprise-gateway"

export const EnterpriseContext = createContext<EnterpriseGateway | undefined>(undefined)

export function EnterpriseProvider({
  gateway,
  children,
}: {
  gateway: EnterpriseGateway | undefined
  children: ReactNode
}) {
  return (
    <EnterpriseContext.Provider value={gateway}>{children}</EnterpriseContext.Provider>
  )
}
