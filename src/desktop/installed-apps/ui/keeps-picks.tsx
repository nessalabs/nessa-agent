import { useContext, useEffect, type ReactNode } from "react"
import { InstalledAppsContext } from "./installed-apps-context"

export function KeepsPicks({
  appId,
  view,
  children,
}: {
  appId: string
  view: string
  children: ReactNode
}) {
  const { pickedCommands } = useContext(InstalledAppsContext)
  useEffect(
    () => pickedCommands.watch({ appId, view }, () => undefined),
    [pickedCommands, appId, view],
  )
  return children
}
