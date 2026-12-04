import { createContext, type ReactNode } from "react"
import { canInstallApps } from "../../../host"
import type { InstalledAppsGateway } from "../adapters/installed-apps-gateway"
import type { OutsideKeysGateway } from "../adapters/outside-keys-gateway"

export interface InstalledAppsContextValue {
  readonly gateway: InstalledAppsGateway | undefined
  readonly outsideKeys: OutsideKeysGateway | undefined
  /** Whether this host can place an installed app: the desktop app, unless composition says. */
  readonly installable: boolean
  /** A fresh request id per change, so a retried change is the same one. */
  readonly requestId: () => string
}

export const InstalledAppsContext = createContext<InstalledAppsContextValue>({
  gateway: undefined,
  outsideKeys: undefined,
  installable: false,
  requestId: () => crypto.randomUUID(),
})

export function InstalledAppsProvider({
  gateway,
  outsideKeys,
  requestId,
  installable,
  children,
}: {
  gateway: InstalledAppsGateway | undefined
  outsideKeys?: OutsideKeysGateway
  requestId?: () => string
  installable?: boolean
  children: ReactNode
}) {
  return (
    <InstalledAppsContext.Provider
      value={{
        gateway,
        outsideKeys,
        installable: installable ?? canInstallApps(),
        requestId: requestId ?? (() => crypto.randomUUID()),
      }}
    >
      {children}
    </InstalledAppsContext.Provider>
  )
}
