import { useContext, useState } from "react"
import { IconButton } from "../../ui/icon-button"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { SidebarRow } from "../../workspace/ui/source-list/sidebar-row"
import { appName } from "../model/app-name"
import { InstalledAppsContext } from "./installed-apps-context"
import { OpenAppBeside } from "./open-app-beside"

export function MountedAppRows() {
  const { mountedApps, setMounted, refresh } = useContext(InstalledAppsContext)
  const sidebar = useSidebarView()
  const [pendingAppId, setPendingAppId] = useState<string | null>(null)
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
            actions={
              <>
                <OpenAppBeside appId={app.appId} />
                <IconButton
                  icon="close"
                  size="sm"
                  label={`Unpin ${appName(app.appId)}`}
                  disabled={pendingAppId === app.appId}
                  onClick={(event) => {
                    event.stopPropagation()
                    if (pendingAppId === app.appId) return
                    setPendingAppId(app.appId)
                    void setMounted(app.appId, false)
                      .then((updated) => {
                        if (updated && !updated.mountedSidebar) {
                          sidebar?.dispatch({ type: "appRemoved", appId: app.appId })
                        }
                      })
                      .catch(() => {
                        refresh()
                      })
                      .finally(() => {
                        setPendingAppId((current) =>
                          current === app.appId ? null : current,
                        )
                      })
                  }}
                />
              </>
            }
          />
        )
      })}
    </>
  )
}
