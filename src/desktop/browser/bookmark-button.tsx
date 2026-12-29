import { useEffect, useImperativeHandle, useRef, useState, type Ref } from "react"
import { chordLabel, chordShortcut } from "../model/keyboard"
import { isMac } from "../adapters/platform"
import { IconButton, type IconButtonSize } from "../ui/icon-button"
import { BookmarkCard } from "./bookmark-card"
import { bookmarkChord, useBookmarks } from "./bookmarks"
import { bookmarkFor, canBookmark, isBookmark } from "./model/bookmarks"

export interface BookmarkControls {
  open(): void
}

interface Shown {
  readonly id: string
  readonly fresh: boolean
}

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
  const { items, status, store } = useBookmarks()
  const saved = bookmarkFor(items, url)
  const [shown, setShown] = useState<Shown | null>(null)
  const button = useRef<HTMLButtonElement>(null)
  const pressedOpen = useRef(false)
  const editing = items
    .filter(isBookmark)
    .find((each) => shown !== null && each.id === store.known(shown.id))
  const open = active && editing !== undefined
  if (shown && !open) setShown(null)
  const listener = useRef(onShown)
  listener.current = onShown
  useEffect(() => {
    if (!open) return
    listener.current?.(true)
    return () => listener.current?.(false)
  }, [open])
  const show = () => {
    const result = store.save(url, title)
    if (result.kind === "added" || result.kind === "held")
      setShown({ id: result.bookmark.id, fresh: result.kind === "added" })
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
        disabled={status !== "ready" || !canBookmark(url, store.limits.address)}
        onPointerEnter={onPrepare}
        onPointerDown={() => {
          pressedOpen.current = open
        }}
        onClick={(event) => {
          if (event.detail > 0 && pressedOpen.current) close()
          else show()
        }}
      />
      {open && shown ? (
        <BookmarkCard
          key={shown.id}
          bookmark={editing}
          fresh={shown.fresh}
          anchor={anchor}
          opener={opener}
          onClose={close}
        />
      ) : null}
    </>
  )
}
