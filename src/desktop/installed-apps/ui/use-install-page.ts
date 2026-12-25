import { useContext } from "react"
import { openInstalledApp } from "../../../host"
import { InstalledAppsContext } from "./installed-apps-context"

export function useInstallPage():
  ((appId: string, page: string) => Promise<boolean>) | undefined {
  const { gateway, installable, listing, setUp, update } =
    useContext(InstalledAppsContext)
  if (!gateway || !installable) return undefined
  return async (appId, page) => {
    const { package: pkg, review } = await gateway.pageStarter(appId, "1.0.0", page)
    const installed =
      listing.kind === "ready" &&
      listing.apps.some((app) => app.pluginId === review.pluginId)
    if (!(await (installed ? update(gateway, pkg) : setUp(gateway, pkg, review))))
      return false
    await openInstalledApp(review.pluginId, pkg, review.digest)
    return true
  }
}
