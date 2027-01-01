import { useState } from "react"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../../../ui/menu"
import { titleOf, type Saved } from "../model/definition"
import { useSaved } from "./definitions-context"
import { LookDialog } from "./look-dialog"

export function ItemMenu({ item, onVersions }: { item: Saved; onVersions?: () => void }) {
  const { gateway, act, busy } = useSaved()
  const [drawing, setDrawing] = useState(false)
  const title = titleOf(item.name)
  return (
    <>
      <DropdownMenu modal={false}>
        <DropdownMenuTrigger asChild>
          <button type="button" className="defs-more" aria-label={`More for ${title}`}>
            <DesktopIcon name="moreHorizontal" size={16} />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">
          {onVersions ? <MenuItem onSelect={onVersions}>See versions</MenuItem> : null}
          {item.archived ? null : (
            <MenuItem onSelect={() => setDrawing(true)}>Change look…</MenuItem>
          )}
          {onVersions || !item.archived ? <MenuSeparator /> : null}
          <MenuItem
            disabled={busy}
            onSelect={() =>
              void act(
                item.archived
                  ? `${title} could not be brought back`
                  : `${title} could not be put away`,
                () => gateway.putAway(item, !item.archived),
              )
            }
          >
            {item.archived ? "Bring back" : "Put away"}
          </MenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      {drawing ? <LookDialog item={item} onClose={() => setDrawing(false)} /> : null}
    </>
  )
}
