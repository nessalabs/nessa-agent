import type { ReactNode } from "react"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useSidebarView } from "../../workspace"
import { showContent } from "../../workspace/adapters/store/commands"
import { useWorkspaceDispatch } from "../../workspace/adapters/store/hooks"
import { useWorkspaceFrame } from "../../workspace/ui/workspace-frame"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"
import { showProject } from "../adapters/store/project-tabs-commands"

export function ProjectContextMenu({
  id,
  pinned,
  onPin,
  children,
}: {
  id: string
  pinned: boolean
  onPin: () => void
  children: ReactNode
}) {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const frame = useWorkspaceFrame()
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent>
        <MenuItem
          onSelect={() => {
            sidebar?.dispatch({ type: "workspaceMoved" })
            dispatch(showContent({ content: "panes" }))
            dispatch(showProject(id))
          }}
        >
          <DesktopIcon name="open" />
          Open
        </MenuItem>
        <MenuItem onSelect={onPin}>
          <DesktopIcon name={pinned ? "unpin" : "pin"} />
          {pinned ? "Unpin from sidebar" : "Pin to sidebar"}
        </MenuItem>
        <MenuSeparator />
        <MenuItem onSelect={() => frame.openChannelSettings(id, {})}>
          <DesktopIcon name="preferences" />
          Project settings…
        </MenuItem>
      </ContextMenuContent>
    </ContextMenu>
  )
}
