import type { ReactNode } from "react"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { useWorkspaceFrame } from "../../workspace/ui/workspace-frame"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../ui/menu"

export function ProjectContextMenu({
  id,
  pinned,
  onOpen,
  onPin,
  children,
}: {
  id: string
  pinned: boolean
  onOpen: () => void
  onPin?: () => void
  children: ReactNode
}) {
  const frame = useWorkspaceFrame()
  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>{children}</ContextMenuTrigger>
      <ContextMenuContent>
        <MenuItem onSelect={onOpen}>
          <DesktopIcon name="open" />
          Open
        </MenuItem>
        {onPin ? (
          <MenuItem onSelect={onPin}>
            <DesktopIcon name={pinned ? "unpin" : "pin"} />
            {pinned ? "Unpin from sidebar" : "Pin to sidebar"}
          </MenuItem>
        ) : null}
        <MenuSeparator />
        <MenuItem onSelect={() => frame.openChannelSettings(id, {})}>
          <DesktopIcon name="preferences" />
          Project settings…
        </MenuItem>
      </ContextMenuContent>
    </ContextMenu>
  )
}
