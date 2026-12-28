import { useEffect, useId, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { ChoiceMenu } from "../ui/choice-menu"
import { composing } from "../ui/composing"
import { MenuItem, MenuSeparator } from "../ui/menu"
import { PointedCard } from "../ui/pointed-card"
import { browserBookmarks, useBookmarks } from "./bookmarks"
import { bookmarkFolders, bookmarkLimits, type Bookmark } from "./model/bookmarks"
import { useBrowserOverlay } from "./browser-runtime"
import "./bookmark-card.css"

export function BookmarkCard({
  bookmark,
  fresh,
  anchor,
  opener,
  onClose,
}: {
  bookmark: Bookmark
  fresh: boolean
  anchor: () => HTMLElement | null
  opener: () => HTMLElement | null
  onClose: () => void
}) {
  const [name, setName] = useState(bookmark.name)
  const [folder, setFolder] = useState<string | null>(null)
  const folders = bookmarkFolders(useBookmarks())
  const field = useRef<HTMLInputElement>(null)
  const id = useId()
  const [placed, setPlaced] = useState("")
  const written = useRef<{ name?: string; folder?: string }>({})
  const label = fresh ? "Bookmark added" : "Edit bookmark"
  useBrowserOverlay(true, placed)
  useEffect(() => {
    field.current?.focus({ preventScroll: true })
    field.current?.select()
  }, [])
  useEffect(
    () => () => {
      browserBookmarks.change(bookmark.id, written.current)
    },
    [bookmark.id],
  )
  const write = (next: { name?: string; folder?: string }) => {
    written.current = { ...written.current, ...next }
  }
  return (
    <PointedCard
      label={label}
      anchor={anchor}
      opener={opener}
      className="bookmark-card"
      onPlaced={setPlaced}
      onDismiss={(by) => {
        if (by === "escape") written.current = {}
        onClose()
      }}
    >
      <form
        onSubmit={(event) => {
          event.preventDefault()
          onClose()
        }}
        onKeyDown={(event) => {
          if (event.key === "Enter" && composing(event)) event.preventDefault()
        }}
      >
        <p className="bookmark-card-title">{label}</p>
        <div className="bookmark-card-fields">
          <label htmlFor={`${id}-name`}>Name</label>
          <Input
            ref={field}
            id={`${id}-name`}
            value={name}
            maxLength={bookmarkLimits.name}
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => {
              setName(event.target.value)
              write({ name: event.target.value })
            }}
          />
          <label htmlFor={folder === null ? undefined : `${id}-folder`}>Folder</label>
          {folder === null ? (
            <ChoiceMenu
              label="Folder"
              align="start"
              className="bookmark-card-folder"
              value={bookmark.folder}
              options={folders.map((each) => ({ id: each.name, label: each.name }))}
              onChange={(next) => browserBookmarks.change(bookmark.id, { folder: next })}
              extra={
                <>
                  <MenuSeparator />
                  <MenuItem onSelect={() => setFolder("")}>New folder…</MenuItem>
                </>
              }
            />
          ) : (
            <Input
              autoFocus
              id={`${id}-folder`}
              value={folder}
              maxLength={bookmarkLimits.folder}
              placeholder="Folder name"
              autoComplete="off"
              onChange={(event) => {
                setFolder(event.target.value)
                write({ folder: event.target.value })
              }}
            />
          )}
        </div>
        <div className="bookmark-card-foot">
          <Button
            type="button"
            variant="plain"
            size="sm"
            className="bookmark-card-remove"
            onClick={() => {
              written.current = {}
              browserBookmarks.remove(bookmark.id)
              onClose()
            }}
          >
            Remove
          </Button>
          <Button type="submit" size="sm">
            Done
          </Button>
        </div>
      </form>
    </PointedCard>
  )
}

export function BookmarksFullCard({
  anchor,
  opener,
  onClose,
}: {
  anchor: () => HTMLElement | null
  opener: () => HTMLElement | null
  onClose: () => void
}) {
  const [placed, setPlaced] = useState("")
  useBrowserOverlay(true, placed)
  return (
    <PointedCard
      label="Bookmark not added"
      anchor={anchor}
      opener={opener}
      className="bookmark-card"
      onPlaced={setPlaced}
      onDismiss={onClose}
    >
      <p className="bookmark-card-title">Bookmark not added</p>
      <p className="bookmark-card-note">
        You have {bookmarkLimits.count.toLocaleString()} bookmarks, the most Nessa keeps.
        Remove one to keep this page.
      </p>
    </PointedCard>
  )
}
