import { useContext } from "react"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { SidebarRow } from "../../workspace/ui/source-list/sidebar-row"
import { appGlyphOf } from "../../ui/app-face/app-glyphs"
import { appName } from "../model/app-name"
import { InstalledAppsContext } from "./installed-apps-context"
import { MountedAppMenu } from "./mounted-app-menu"

export function MountedAppRows() {
  const { mountedApps } = useContext(InstalledAppsContext)
  const sidebar = useSidebarView()
  if (mountedApps.length === 0) return null
  return (
    <>
      {mountedApps.map((app) => {
        const active =
          sidebar?.state.view === "app" && sidebar.state.appId === app.pluginId
        return (
          <SidebarRow
            key={app.pluginId}
            className="sidebar-mounted-app"
            icon={appGlyphOf(app.pluginId) ?? "installApp"}
            label={appName(app.pluginId)}
            active={active}
            current={active}
            onClick={() => sidebar?.dispatch({ type: "showApp", appId: app.pluginId })}
            actions={<MountedAppMenu appId={app.pluginId} />}
          />
        )
      })}
    </>
  )
}
