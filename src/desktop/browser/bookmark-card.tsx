import { useEffect, useId, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { ChoiceMenu } from "../ui/choice-menu"
import { composing } from "../../dom/composing"
import { MenuItem, MenuSeparator } from "../ui/menu"
import { PointedCard } from "../ui/pointed-card"
import { useBookmarks } from "./bookmarks"
import {
  bookmarkFolders,
  filedSteps,
  type Bookmark,
  type BookmarkFiling,
} from "./model/bookmarks"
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
  const { items, store } = useBookmarks()
  const field = useRef<HTMLInputElement>(null)
  const id = useId()
  const [placed, setPlaced] = useState("")
  const written = useRef<BookmarkFiling>({})
  const label = fresh ? "Bookmark added" : "Edit bookmark"
  useBrowserOverlay(true, placed)
  useEffect(() => {
    field.current?.focus({ preventScroll: true })
    field.current?.select()
  }, [])
  useEffect(
    () => () => {
      const filing = written.current
      written.current = {}
      store.change(
        filedSteps(store.view().items, store.known(bookmark.id), filing, {
          name: store.limits.name,
          newId: store.newId,
        }),
      )
    },
    [bookmark.id, store],
  )
  const write = (next: BookmarkFiling) => {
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
            maxLength={store.limits.name}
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
              value={bookmark.folder ?? ""}
              options={bookmarkFolders(items).map((each) => ({
                id: each.id ?? "",
                label: each.path,
              }))}
              onChange={(next) =>
                store.change([
                  { kind: "move", id: bookmark.id, folder: next || null, before: null },
                ])
              }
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
              maxLength={store.limits.name}
              placeholder="Folder name"
              autoComplete="off"
              onChange={(event) => {
                setFolder(event.target.value)
                write({ newFolder: event.target.value })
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
              store.change([{ kind: "delete", id: bookmark.id }])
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
