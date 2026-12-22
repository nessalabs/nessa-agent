import { useContext } from "react"
import { InstalledAppsContext } from "./installed-apps-context"

export function useAppProject(appId: string): string | undefined {
  const { listing } = useContext(InstalledAppsContext)
  return listing.kind === "ready"
    ? listing.apps.find((app) => app.appId === appId)?.setup?.projectId
    : undefined
}
