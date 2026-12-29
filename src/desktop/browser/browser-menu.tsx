import { useImperativeHandle, useState, type Ref } from "react"
import { Minus, Plus } from "lucide-react"
import { IconButton } from "../ui/icon-button"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
  MenuShortcut,
  useAfterMenuCloses,
} from "../ui/menu"
import { chordLabel } from "../model/keyboard"
import { isMac } from "../adapters/platform"
import { useClipboardWrite } from "../../conversation"
import { useRaiseFailure, useResolveFailure } from "../toasts"
import { BookmarksSubmenu } from "./bookmark-menu"
import { bookmarkChord, useBookmarks } from "./bookmarks"
import { bookmarkFor, canBookmark } from "./model/bookmarks"
import { validHttpUrl } from "./browser-address"
import { useBrowserOverlay } from "./browser-runtime"
import { pageZoom, zoomLabel } from "./page-zoom"

export interface BrowserMenuControls {
  leaveFor(next: () => void): void
}

export type BrowserMenuActions = {
  controlRef?: Ref<BrowserMenuControls>
  url: string
  bookmarkUrl: string
  title: string | null
  onBookmark: () => void
  onOpenUrl: (url: string) => void
  zoom: number
  onZoom: (factor: number) => void
  onPrint: () => void
  onDownloads: () => void
  private: boolean
  onPrivate: () => void
  onHistory?: () => void
  onBookmarks?: () => void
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
  useImperativeHandle(actions.controlRef, () => ({
    leaveFor(next) {
      if (!open) return next()
      menu.choose(next)()
      setOpen(false)
    },
  }))
  const { zoom, ready, url, title } = actions
  const bookmarks = useBookmarks()
  const { address: longest } = bookmarks.store.limits
  const saved = bookmarkFor(bookmarks.items, actions.bookmarkUrl) !== null
  const write = useClipboardWrite()
  const raise = useRaiseFailure()
  const resolve = useResolveFailure()
  const linked = validHttpUrl(url) !== null
  const send = async (
    key: string,
    title: string,
    work: () => Promise<void> | undefined,
  ) => {
    try {
      await work()
      resolve(key)
    } catch (cause) {
      if (cause instanceof DOMException && cause.name === "AbortError") return
      raise({ key, title, body: "Try again in a moment." })
    }
  }
  const shares = typeof navigator !== "undefined" && "share" in navigator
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
        <MenuItem
          disabled={
            bookmarks.status !== "ready" || !canBookmark(actions.bookmarkUrl, longest)
          }
          onSelect={menu.choose(actions.onBookmark)}
        >
          {saved ? "Edit bookmark…" : "Bookmark this page"}
          <MenuShortcut>{chordLabel(bookmarkChord, isMac)}</MenuShortcut>
        </MenuItem>
        {write ? (
          <MenuItem
            disabled={!linked}
            onSelect={() =>
              void send("browser:copy-link", "Couldn’t copy the link", () => write(url))
            }
          >
            Copy link
          </MenuItem>
        ) : null}
        {shares ? (
          <MenuItem
            disabled={!linked}
            onSelect={() =>
              void send("browser:share-link", "Couldn’t share the link", () =>
                navigator.share({ url, ...(title ? { title } : {}) }),
              )
            }
          >
            Share…
          </MenuItem>
        ) : null}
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
        <BookmarksSubmenu
          onOpen={actions.onOpenUrl}
          onShowAll={actions.onBookmarks && menu.choose(actions.onBookmarks)}
        />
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
