import {
  useEffect,
  useImperativeHandle,
  useRef,
  useState,
  type ReactNode,
  type Ref,
} from "react"
import { chordLabel, chordShortcut } from "../model/keyboard"
import { isMac } from "../adapters/platform"
import { IconButton, type IconButtonSize } from "../ui/icon-button"
import { BookmarkCard, BookmarksFullCard } from "./bookmark-card"
import { bookmarkChord, browserBookmarks, useBookmarks } from "./bookmarks"
import { bookmarkFor, canBookmark } from "./model/bookmarks"

export interface BookmarkControls {
  open(): void
}

type Shown =
  | { readonly kind: "bookmark"; readonly id: string; readonly fresh: boolean }
  | { readonly kind: "full" }

export function BookmarkButton({
  url,
  title,
  active = true,
  size,
  standIn,
  controlRef,
  onPrepare,
  onShown,
}: {
  url: string
  title: string | null
  active?: boolean
  size?: IconButtonSize
  standIn?: string
  controlRef?: Ref<BookmarkControls>
  onPrepare?: () => void
  onShown?: (shown: boolean) => void
}) {
  const bookmarks = useBookmarks()
  const saved = bookmarkFor(bookmarks, url)
  const [shown, setShown] = useState<Shown | null>(null)
  const button = useRef<HTMLButtonElement>(null)
  const pressedOpen = useRef(false)
  const editing =
    shown?.kind === "bookmark"
      ? bookmarks.find((each) => each.id === shown.id)
      : undefined
  const open = active && (shown?.kind === "full" || editing !== undefined)
  if (shown && !open) setShown(null)
  const listener = useRef(onShown)
  listener.current = onShown
  useEffect(() => {
    if (!open) return
    listener.current?.(true)
    return () => listener.current?.(false)
  }, [open])
  const show = () => {
    const result = browserBookmarks.save(url, title)
    if (result.kind === "notAPage") return
    setShown(
      result.kind === "full"
        ? { kind: "full" }
        : { kind: "bookmark", id: result.bookmark.id, fresh: result.kind === "added" },
    )
  }
  useImperativeHandle(controlRef, () => ({ open: show }))
  const opener = () => button.current
  const anchor = () => {
    const at = button.current
    if (!at || at.offsetWidth > 0 || !standIn) return at
    return (
      at.closest(".workspace-browser-toolbar")?.querySelector<HTMLElement>(standIn) ?? at
    )
  }
  const close = () => setShown(null)
  let card: ReactNode = null
  if (open && editing && shown?.kind === "bookmark")
    card = (
      <BookmarkCard
        key={editing.id}
        bookmark={editing}
        fresh={shown.fresh}
        anchor={anchor}
        opener={opener}
        onClose={close}
      />
    )
  else if (open)
    card = <BookmarksFullCard anchor={anchor} opener={opener} onClose={close} />
  return (
    <>
      <IconButton
        ref={button}
        icon="bookmark"
        label={saved ? "Edit bookmark" : "Bookmark this page"}
        shortcut={chordLabel(bookmarkChord, isMac)}
        aria-keyshortcuts={chordShortcut(bookmarkChord, isMac)}
        className="browser-bookmark"
        size={size}
        aria-pressed={saved !== null}
        aria-haspopup="dialog"
        aria-expanded={open}
        disabled={!canBookmark(url)}
        onPointerEnter={onPrepare}
        onPointerDown={() => {
          pressedOpen.current = open
        }}
        onClick={(event) => {
          if (event.detail > 0 && pressedOpen.current) close()
          else show()
        }}
      />
      {card}
    </>
  )
}
