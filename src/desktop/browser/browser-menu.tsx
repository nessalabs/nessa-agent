import { useRef, useState } from "react"
import { Minus, Plus } from "lucide-react"
import { DesktopIcon } from "../ui/icons"
import { IconButton } from "../ui/icon-button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../ui/menu"
import { useBrowserOverlay } from "./overlay-hold"
import { pageZoom, zoomLabel } from "./page-zoom"

export type BrowserMenuActions = {
  zoom: number
  onZoom: (factor: number) => void
  onPrint: () => void
  onDownloads: () => void
  /** Absent where the browser has no History to open, such as a side panel. */
  onHistory?: () => void
  onClearData: () => void
  onOpenInBrowser: () => void
  onSettings: () => void
  /** The page is ready for the page actions (zoom, print, open in browser). */
  ready: boolean
  /** Called as the pointer comes to the button, before the menu opens. */
  onPrepare: () => void
}

/** The browser toolbar's ⋯ menu, the way a browser keeps its own options. */
export function BrowserMenu(actions: BrowserMenuActions) {
  const [open, setOpen] = useState(false)
  // A chosen item runs once the menu has closed and let focus go: while it
  // closes, the menu still holds focus, and Settings or a sheet opened from
  // it would have its focus pulled back into the closing menu.
  const chosen = useRef<(() => void) | null>(null)
  const choose = (action: () => void) => () => {
    chosen.current = action
  }
  useBrowserOverlay(open)
  const { zoom, ready } = actions
  return (
    <DropdownMenu open={open} onOpenChange={setOpen}>
      <DropdownMenuTrigger asChild>
        <IconButton
          icon="moreHorizontal"
          label="More"
          className="workspace-browser-more"
          onPointerEnter={actions.onPrepare}
          onFocus={actions.onPrepare}
        />
      </DropdownMenuTrigger>
      <DropdownMenuContent
        align="end"
        sideOffset={6}
        className="workspace-browser-menu"
        data-browser-menu=""
        onCloseAutoFocus={(event) => {
          const action = chosen.current
          chosen.current = null
          if (!action) return
          event.preventDefault()
          action()
        }}
      >
        <div className="workspace-browser-menu-zoom" role="group" aria-label="Zoom">
          <span>Zoom</span>
          <span className="workspace-browser-menu-zoom-controls">
            <IconButton
              icon={<Minus />}
              size="sm"
              label="Zoom out"
              disabled={!ready || pageZoom.out(zoom) === zoom}
              onClick={() => actions.onZoom(pageZoom.out(zoom))}
            />
            <button
              type="button"
              className="workspace-browser-menu-zoom-value"
              aria-label="Actual size"
              disabled={!ready || zoom === 1}
              onClick={() => actions.onZoom(1)}
            >
              {zoomLabel(zoom)}
            </button>
            <IconButton
              icon={<Plus />}
              size="sm"
              label="Zoom in"
              disabled={!ready || pageZoom.in(zoom) === zoom}
              onClick={() => actions.onZoom(pageZoom.in(zoom))}
            />
          </span>
        </div>
        <MenuItem disabled={!ready} onSelect={choose(actions.onPrint)}>
          Print…
        </MenuItem>
        <MenuSeparator />
        <MenuItem onSelect={choose(actions.onDownloads)}>Downloads</MenuItem>
        {actions.onHistory ? (
          <MenuItem onSelect={choose(actions.onHistory)}>History</MenuItem>
        ) : null}
        <MenuItem onSelect={choose(actions.onClearData)}>Clear browsing data…</MenuItem>
        <MenuSeparator />
        <MenuItem disabled={!ready} onSelect={choose(actions.onOpenInBrowser)}>
          Open in default browser
        </MenuItem>
        <MenuItem onSelect={choose(actions.onSettings)}>
          Browser settings
          <DesktopIcon name="chevronRight" className="workspace-browser-menu-go" />
        </MenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
