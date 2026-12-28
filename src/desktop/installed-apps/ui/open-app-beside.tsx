import { useContext } from "react"
import { IconButton } from "../../ui/icon-button"
import { openAppView } from "../../workspace/adapters/store/commands"
import { useWorkspaceDispatch } from "../../workspace/adapters/store/hooks"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { appName } from "../model/app-name"
import { sidebarView } from "../model/app-views"
import { InstalledAppsContext } from "./installed-apps-context"

export function useOpenAppBeside(appId: string): (() => void) | undefined {
  const { mountedApps } = useContext(InstalledAppsContext)
  const sidebar = useSidebarView()
  const dispatch = useWorkspaceDispatch()
  const app = mountedApps.find((each) => each.pluginId === appId)
  const view = app && sidebarView(app)
  if (!view?.places.includes("pane")) return undefined
  return () => {
    sidebar?.dispatch({ type: "workspaceMoved" })
    dispatch(openAppView({ app: { appId, view: view.id }, beside: true }))
  }
}

export function OpenAppBeside({ appId }: { appId: string }) {
  const open = useOpenAppBeside(appId)
  if (!open) return null
  return (
    <IconButton
      icon="openBeside"
      size="tab"
      label={`Open ${appName(appId)} Beside`}
      onClick={(event) => {
        event.stopPropagation()
        open()
      }}
    />
  )
}
