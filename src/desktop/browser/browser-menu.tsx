import { useState } from "react"
import { Minus, Plus } from "lucide-react"
import { IconButton } from "../ui/icon-button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
  useAfterMenuCloses,
} from "../ui/menu"
import { useBrowserOverlay } from "./overlay-hold"
import { pageZoom, zoomLabel } from "./page-zoom"

export type BrowserMenuActions = {
  zoom: number
  onZoom: (factor: number) => void
  onPrint: () => void
  onDownloads: () => void
  private: boolean
  onPrivate: () => void
  onHistory?: () => void
  onClearData: () => void
  onOpenInBrowser: () => void
  onSettings: () => void
  onReload: () => void
  onForward: () => void
  canGoForward: boolean
  ready: boolean
  onPrepare: () => void
}

export function BrowserMenu(actions: BrowserMenuActions) {
  const [open, setOpen] = useState(false)
  const menu = useAfterMenuCloses()
  useBrowserOverlay(open)
  const { zoom, ready } = actions
  return (
    <DropdownMenu
      open={open}
      onOpenChange={(next) => {
        setOpen(next)
        menu.onOpenChange(next)
      }}
    >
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
        onCloseAutoFocus={menu.onCloseAutoFocus}
      >
        <MenuItem disabled={!ready} onSelect={actions.onReload}>
          Reload
        </MenuItem>
        <MenuItem disabled={!actions.canGoForward} onSelect={actions.onForward}>
          Forward
        </MenuItem>
        <MenuSeparator />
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
        <MenuItem disabled={!ready} onSelect={actions.onPrint}>
          Print…
        </MenuItem>
        <MenuSeparator />
        <MenuItem onSelect={menu.choose(actions.onDownloads)}>Downloads</MenuItem>
        <MenuItem onSelect={menu.choose(actions.onPrivate)}>
          {actions.private ? "Leave private browsing" : "Private browsing"}
        </MenuItem>
        {actions.onHistory ? (
          <MenuItem onSelect={menu.choose(actions.onHistory)}>History</MenuItem>
        ) : null}
        <MenuItem onSelect={menu.choose(actions.onClearData)}>
          Clear browsing data…
        </MenuItem>
        <MenuSeparator />
        <MenuItem disabled={!ready} onSelect={actions.onOpenInBrowser}>
          Open in default browser
        </MenuItem>
        <MenuItem onSelect={menu.choose(actions.onSettings)}>Browser settings…</MenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}
