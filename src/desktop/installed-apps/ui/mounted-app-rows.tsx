import { useContext } from "react"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { SidebarRow } from "../../workspace/ui/source-list/sidebar-row"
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
        const active = sidebar?.state.view === "app" && sidebar.state.appId === app.appId
        return (
          <SidebarRow
            key={app.appId}
            className="sidebar-mounted-app"
            icon="installApp"
            label={appName(app.appId)}
            active={active}
            current={active}
            onClick={() => sidebar?.dispatch({ type: "showApp", appId: app.appId })}
            actions={<MountedAppMenu appId={app.appId} />}
          />
        )
      })}
    </>
  )
}
