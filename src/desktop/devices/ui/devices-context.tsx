import { createContext, type ReactNode } from "react"
import type { DevicesGateway } from "../adapters/devices-gateway"

export type RunInTerminal = (command: string) => Promise<void>

export const DevicesTerminalContext = createContext<RunInTerminal | undefined>(undefined)

export const DevicesGatewayContext = createContext<DevicesGateway | undefined>(undefined)

export function DevicesProvider({
  gateway,
  children,
}: {
  gateway: DevicesGateway | undefined
  children: ReactNode
}) {
  return (
    <DevicesGatewayContext.Provider value={gateway}>
      {children}
    </DevicesGatewayContext.Provider>
  )
}
