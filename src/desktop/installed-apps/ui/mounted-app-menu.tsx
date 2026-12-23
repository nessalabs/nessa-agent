import { useContext, useState } from "react"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../ui/menu"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import { useRaiseFailure } from "../../toasts"
import { refusalWords } from "../adapters/installed-apps-gateway"
import { unseenRefusal } from "../model/app-changes"
import { appName } from "../model/app-name"
import { InstalledAppsContext } from "./installed-apps-context"
import { useOpenAppBeside } from "./open-app-beside"

export function MountedAppMenu({ appId }: { appId: string }) {
  const { setMounted, refresh } = useContext(InstalledAppsContext)
  const sidebar = useSidebarView()
  const openBeside = useOpenAppBeside(appId)
  const raise = useRaiseFailure()
  const [unpinning, setUnpinning] = useState(false)
  const unpin = () => {
    setUnpinning(true)
    void setMounted(appId, false)
      .then((updated) => {
        if (updated && !updated.mountedSidebar)
          sidebar?.dispatch({ type: "appRemoved", appId })
      })
      .catch((cause: unknown) => {
        raise(unseenRefusal({ appId, change: "pin" }, refusalWords(cause)))
        refresh()
      })
      .finally(() => setUnpinning(false))
  }
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <IconButton
          icon="moreHorizontal"
          size="sm"
          label={`More for ${appName(appId)}`}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="start">
        {openBeside ? (
          <MenuItem onSelect={openBeside}>
            <DesktopIcon name="openBeside" />
            Open Beside
          </MenuItem>
        ) : null}
        <MenuItem disabled={unpinning} onSelect={unpin}>
          <DesktopIcon name="unpin" />
          Unpin from sidebar
        </MenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
