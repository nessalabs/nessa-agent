import {
  memo,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type PointerEvent,
  type ReactNode,
} from "react"
import { createPortal } from "react-dom"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { Input } from "@nessa-ui/react/input"
import { SearchField } from "@nessa-ui/react/search-field"
import { storedPreference } from "../../adapters/stored-preference"
import { hostPath } from "../../browser/browser-address"
import { bookmarkChord, useBookmarks } from "../../browser/bookmarks"
import {
  bookmarkRows,
  dropAt,
  foundBookmarks,
  heldCounts,
  type BookmarkDrop,
  type BookmarkRow,
} from "../../browser/model/bookmark-rows"
import {
  bookmarkFolders,
  fitsIn,
  folderPath,
  foldersAbove,
  heldBy,
  isBookmark,
  isWithin,
  itemById,
  itemWithAll,
  neighbours,
  newFolderName,
  nextTo,
  plainName,
  topFolderName,
  type BookmarkItem,
  type BookmarkStep,
} from "../../browser/model/bookmarks"
import { SiteIcon } from "../../browser/site-icon"
import { isMac } from "../../adapters/platform"
import { chordLabel } from "../../model/keyboard"
import { composing } from "../../ui/composing"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { ListRow } from "../../ui/list-row"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
  MenuShortcut,
  MenuSub,
  MenuSubContent,
  MenuSubTrigger,
  useAfterMenuCloses,
} from "../../ui/menu"
import { dragBookmark, type BookmarkDrag } from "./bookmark-drag"
import "./project-chats.css"
import "./project-bookmarks.css"

const rowHeight = 48
const levelStep = 24
const opensAfterMs = 600

const closedFolders = storedPreference<ReadonlySet<string>>({
  key: "nessa.bookmark-folders-closed",
  parse(stored) {
    try {
      const ids: unknown = JSON.parse(typeof stored === "string" ? stored : "[]")
      return new Set(Array.isArray(ids) ? ids.filter((id) => typeof id === "string") : [])
    } catch {
      return new Set()
    }
  },
  serialize: (ids) => JSON.stringify([...ids]),
})

interface RowActions {
  open(item: BookmarkItem): void
  rename(id: string): void
  named(id: string, name: string | null): void
  remove(id: string): void
  move(id: string, folder: string | null, before: string | null): void
  shift(id: string, way: "up" | "down"): void
  addFolder(within: string | null): void
  drag(event: PointerEvent<HTMLElement>, row: BookmarkRow): void
  roomInside(id: string): boolean
  ways(id: string): ReturnType<typeof neighbours>
  folders(id: string): readonly { readonly id: string | null; readonly path: string }[]
}

const sameDrop = (one: BookmarkDrop | null, other: BookmarkDrop | null) =>
  JSON.stringify(one) === JSON.stringify(other)

export function ProjectBookmarks({ onOpen }: { onOpen: (url: string) => void }) {
  const { items, status, store } = useBookmarks()
  const [query, setQuery] = useState("")
  const [closed, setClosed] = closedFolders.usePreference()
  const [naming, setNaming] = useState<string | null>(null)
  const [deleting, setDeleting] = useState<string | null>(null)
  const [carried, setCarried] = useState<string | null>(null)
  const [drop, setDrop] = useState<BookmarkDrop | null>(null)
  const list = useRef<HTMLUListElement>(null)
  const ghost = useRef<HTMLDivElement>(null)
  const focusNext = useRef<string | null>(null)
  const dragging = useRef<BookmarkDrag | null>(null)
  const searched = query.trim()
  const rows = useMemo(
    () =>
      searched
        ? foundBookmarks(items, searched).map((item) => ({ item, level: 0, open: false }))
        : bookmarkRows(items, closed),
    [items, closed, searched],
  )
  const counts = useMemo(() => heldCounts(items), [items])
  const now = { items, rows, closed, drop, onOpen, setClosed, searched }
  const latest = useRef(now)
  useLayoutEffect(() => {
    latest.current = now
  })

  useLayoutEffect(() => {
    dragging.current?.again()
  }, [rows])
  useEffect(() => () => dragging.current?.cancel(), [])

  const setFolderOpen = useCallback((id: string, open: boolean) => {
    const next = new Set(latest.current.closed)
    if (open) next.delete(id)
    else next.add(id)
    latest.current.setClosed(next)
  }, [])

  const openAbove = useCallback((folder: string | null) => {
    const next = new Set(latest.current.closed)
    for (const id of foldersAbove(latest.current.items, folder)) next.delete(id)
    if (next.size < latest.current.closed.size) latest.current.setClosed(next)
  }, [])

  const into = drop?.mark.kind === "into" ? drop.mark.id : null
  useEffect(() => {
    if (into === null || !latest.current.closed.has(into)) return
    const timer = setTimeout(() => setFolderOpen(into, true), opensAfterMs)
    return () => clearTimeout(timer)
  }, [into, setFolderOpen])

  useLayoutEffect(() => {
    const id = focusNext.current
    if (id === null) return
    const row = list.current?.querySelector<HTMLElement>(
      `[data-bookmark="${CSS.escape(id)}"] .project-bookmarks-row`,
    )
    if (!row) return
    focusNext.current = null
    row.focus({ preventScroll: true })
    row.scrollIntoView({ block: "nearest" })
  }, [rows, naming])

  const actions = useMemo<RowActions>(() => {
    const change = (...steps: readonly BookmarkStep[]) => store.change(steps)
    const removeNow = (id: string) => {
      const { items: held } = latest.current
      const beside = neighbours(held, id).up?.before ?? null
      focusNext.current = nextTo(held, id) ?? beside ?? itemById(held, id)?.folder ?? null
      change({ kind: "delete", id })
    }
    return {
      open(item) {
        if (isBookmark(item)) return latest.current.onOpen(item.url)
        if (!latest.current.searched)
          return setFolderOpen(item.id, latest.current.closed.has(item.id))
        focusNext.current = item.id
        openAbove(item.id)
        setQuery("")
      },
      rename: setNaming,
      named(id, typed) {
        focusNext.current = id
        setNaming(null)
        const name = plainName(typed ?? "", store.limits.name)
        if (name && name !== itemById(latest.current.items, id)?.name)
          change({ kind: "rename", id, name })
      },
      remove(id) {
        if (heldBy(latest.current.items, id).length > 0) setDeleting(id)
        else removeNow(id)
      },
      move(id, folder, before) {
        focusNext.current = id
        openAbove(folder)
        change({ kind: "move", id, folder, before })
      },
      shift(id, way) {
        const place = neighbours(latest.current.items, id)[way]
        if (!place || latest.current.searched) return
        focusNext.current = id
        change({ kind: "move", id, ...place })
      },
      addFolder(within) {
        const id = store.newId()
        const first = heldBy(latest.current.items, within)[0]?.id ?? null
        setQuery("")
        openAbove(within)
        change({
          kind: "add",
          id,
          name: newFolderName,
          url: null,
          folder: within,
          before: first,
        })
        setNaming(id)
      },
      drag(event, row) {
        if (latest.current.searched) return
        const { id } = row.item
        const show = (next: BookmarkDrop | null) => {
          latest.current = { ...latest.current, drop: next }
          setDrop((shown) => (sameDrop(shown, next) ? shown : next))
        }
        dragging.current = dragBookmark(event, {
          list: () => list.current,
          ghost: () => ghost.current,
          rowHeight,
          step: levelStep,
          level: row.level,
          onStart: () => setCarried(id),
          onMove: (point) =>
            show(
              point &&
                dropAt(
                  latest.current.rows,
                  latest.current.items,
                  id,
                  point,
                  store.limits.foldersDeep,
                ),
            ),
          onEnd(dropped) {
            dragging.current = null
            const place = latest.current.drop
            setCarried(null)
            show(null)
            if (!dropped || !place) return
            focusNext.current = id
            change({ kind: "move", id, folder: place.folder, before: place.before })
          },
        })
      },
      ways: (id) => neighbours(latest.current.items, id),
      roomInside: (id) =>
        fitsIn(latest.current.items, null, id, store.limits.foldersDeep),
      folders(id) {
        const { items: held } = latest.current
        const from = itemById(held, id)?.folder ?? null
        return bookmarkFolders(held).filter(
          (each) =>
            each.id !== from &&
            !isWithin(held, each.id, id) &&
            fitsIn(held, id, each.id, store.limits.foldersDeep),
        )
      },
    }
  }, [store, setFolderOpen, openAbove])

  const carriedItem = carried === null ? null : itemById(items, carried)
  const deletingItem = deleting === null ? null : itemById(items, deleting)
  const ready = status === "ready"
  const carriedIds = useMemo(
    () =>
      new Set(carried === null ? [] : itemWithAll(items, carried).map((each) => each.id)),
    [items, carried],
  )
  let empty: ReactNode = null
  if (status === "unread" && items.length === 0)
    empty = (
      <EmptyState
        className="project-chats-empty"
        title="Couldn’t read your bookmarks"
        description="Nessa keeps trying."
      />
    )
  else if (status !== "reading" && rows.length === 0)
    empty = (
      <EmptyState
        className="project-chats-empty"
        title={searched ? `No bookmarks match “${searched}”` : "No bookmarks yet"}
        description={
          searched
            ? undefined
            : `Press ${chordLabel(bookmarkChord, isMac)} on a web page to keep it here.`
        }
      />
    )
  return (
    <div className="project-chats project-bookmarks desktop-slim-scroll">
      <div className="project-chats-in">
        <div className="project-chats-head">
          <h1 className="project-chats-title">{topFolderName}</h1>
          <SearchField
            className="project-chats-search"
            aria-label="Search bookmarks"
            placeholder="Search"
            value={query}
            onValueChange={setQuery}
            onKeyDown={(event) => {
              if (event.key !== "Escape") return
              setQuery("")
              event.currentTarget.blur()
            }}
          />
          <Button
            variant="tinted"
            size="30"
            className="project-bookmarks-new"
            disabled={!ready}
            onClick={() => actions.addFolder(null)}
          >
            New folder
          </Button>
        </div>
        {status === "unread" && !empty ? (
          <p className="project-chats-notice" role="status">
            Couldn’t read your bookmarks. These are the last ones Nessa knows.
          </p>
        ) : null}
        {empty ?? (
          <ul
            ref={list}
            className="project-chats-rows project-bookmarks-rows"
            aria-label="Bookmarks"
            data-carrying={carriedItem ? "" : undefined}
          >
            {rows.map((row) => (
              <BookmarkListRow
                key={row.item.id}
                item={row.item}
                level={row.level}
                open={row.open}
                count={counts.get(row.item.id) ?? 0}
                inside={searched ? folderPath(items, row.item.folder) : null}
                naming={naming === row.item.id}
                carried={carriedIds.has(row.item.id)}
                into={into === row.item.id}
                longest={store.limits.name}
                actions={actions}
              />
            ))}
            {drop?.mark.kind === "gap" ? (
              <li
                aria-hidden="true"
                className="project-bookmarks-gap"
                style={rowStyle(drop.mark.level, drop.mark.row)}
              />
            ) : null}
          </ul>
        )}
      </div>
      {carriedItem
        ? createPortal(
            <div ref={ghost} className="project-bookmarks-ghost" aria-hidden="true">
              <ItemIcon item={carriedItem} />
              <span>{carriedItem.name}</span>
            </div>,
            document.body,
          )
        : null}
      {deletingItem ? (
        <DeleteFolderDialog
          name={deletingItem.name}
          count={counts.get(deletingItem.id) ?? 0}
          onClose={() => setDeleting(null)}
          onDelete={() => {
            setDeleting(null)
            store.change([{ kind: "delete", id: deletingItem.id }])
          }}
        />
      ) : null}
    </div>
  )
}

const rowStyle = (level: number, row?: number) =>
  ({
    "--bookmark-level": level,
    ...(row === undefined ? {} : { "--bookmark-row": row }),
  }) as CSSProperties

const bookmarksCounted = (count: number) =>
  count === 0 ? "No bookmarks" : count === 1 ? "1 bookmark" : `${count} bookmarks`

function ItemIcon({ item }: { item: BookmarkItem }) {
  if (isBookmark(item)) return <SiteIcon url={item.url} />
  return <DesktopIcon name="folder" />
}

const BookmarkListRow = memo(function BookmarkListRow({
  item,
  level,
  open,
  count,
  inside,
  naming,
  carried,
  into,
  longest,
  actions,
}: {
  item: BookmarkItem
  level: number
  open: boolean
  count: number
  inside: string | null
  naming: boolean
  carried: boolean
  into: boolean
  longest: number
  actions: RowActions
}) {
  const after = useAfterMenuCloses()
  const folder = !isBookmark(item)
  const place = isBookmark(item) ? hostPath(item.url) : bookmarksCounted(count)
  const lead = (
    <>
      {inside === null ? (
        <span className="project-bookmarks-turn" data-open={open || undefined}>
          {folder ? <DesktopIcon name="chevronRight" size={14} /> : null}
        </span>
      ) : null}
      <ItemIcon item={item} />
    </>
  )
  if (naming)
    return (
      <li
        className="project-bookmarks-item"
        data-bookmark={item.id}
        style={rowStyle(level)}
      >
        <NameField lead={lead} item={item} longest={longest} onDone={actions.named} />
      </li>
    )
  const items = (
    <RowItems
      item={item}
      actions={actions}
      searching={inside !== null}
      choose={after.choose}
    />
  )
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.repeat && !event.altKey) return
    const { key } = event
    if (event.altKey && (key === "ArrowUp" || key === "ArrowDown"))
      actions.shift(item.id, key === "ArrowUp" ? "up" : "down")
    else if (key === "F2") actions.rename(item.id)
    else if (key === "Delete" || (event.metaKey && key === "Backspace"))
      actions.remove(item.id)
    else if (
      folder &&
      inside === null &&
      ((key === "ArrowRight" && !open) || (key === "ArrowLeft" && open))
    )
      actions.open(item)
    else return
    event.preventDefault()
  }
  return (
    <li
      className="project-bookmarks-item"
      data-bookmark={item.id}
      data-carried={carried || undefined}
      data-into={into || undefined}
      style={rowStyle(level)}
    >
      <ContextMenu onOpenChange={after.onOpenChange}>
        <ContextMenuTrigger asChild>
          <ListRow
            as="button"
            className="project-chats-row project-bookmarks-row"
            leading={lead}
            title={item.name}
            description={inside === null ? place : `${place} · ${inside}`}
            aria-expanded={folder && inside === null ? open : undefined}
            aria-keyshortcuts="F2 Delete Alt+ArrowUp Alt+ArrowDown"
            onPointerDown={(event) => actions.drag(event, { item, level, open })}
            onKeyDown={onKeyDown}
            onClick={() => actions.open(item)}
          />
        </ContextMenuTrigger>
        <ContextMenuContent onCloseAutoFocus={after.onCloseAutoFocus}>
          {items}
        </ContextMenuContent>
      </ContextMenu>
      <DropdownMenu onOpenChange={after.onOpenChange}>
        <DropdownMenuTrigger asChild>
          <IconButton
            icon="moreHorizontal"
            size="sm"
            className="project-bookmarks-more"
            label={`More for ${item.name}`}
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" onCloseAutoFocus={after.onCloseAutoFocus}>
          {items}
        </DropdownMenuContent>
      </DropdownMenu>
    </li>
  )
})

function RowItems({
  item,
  actions,
  searching,
  choose,
}: {
  item: BookmarkItem
  actions: RowActions
  searching: boolean
  choose: (action: () => void) => () => void
}) {
  const folder = !isBookmark(item)
  const folders = actions.folders(item.id)
  const ways = actions.ways(item.id)
  return (
    <>
      {folder ? (
        <MenuItem
          disabled={!actions.roomInside(item.id)}
          onSelect={choose(() => actions.addFolder(item.id))}
        >
          <DesktopIcon name="folderAdd" />
          New folder inside
        </MenuItem>
      ) : (
        <MenuItem onSelect={() => actions.open(item)}>
          <DesktopIcon name="open" />
          Open
        </MenuItem>
      )}
      <MenuItem onSelect={choose(() => actions.rename(item.id))}>
        <DesktopIcon name="rename" />
        Rename
        <MenuShortcut>F2</MenuShortcut>
      </MenuItem>
      <MenuSub>
        <MenuSubTrigger disabled={folders.length === 0}>
          <DesktopIcon name="folder" />
          Move to
        </MenuSubTrigger>
        <MenuSubContent
          sideOffset={4}
          className="project-bookmarks-folders desktop-slim-scroll"
        >
          {folders.map((each) => (
            <MenuItem
              key={each.id ?? ""}
              onSelect={choose(() => actions.move(item.id, each.id, null))}
            >
              {each.path}
            </MenuItem>
          ))}
        </MenuSubContent>
      </MenuSub>
      {searching ? null : (
        <>
          <MenuItem
            disabled={!ways.up}
            onSelect={choose(() => actions.shift(item.id, "up"))}
          >
            <DesktopIcon name="chevronUp" />
            Move up
            <MenuShortcut>{isMac ? "⌥↑" : "Alt+↑"}</MenuShortcut>
          </MenuItem>
          <MenuItem
            disabled={!ways.down}
            onSelect={choose(() => actions.shift(item.id, "down"))}
          >
            <DesktopIcon name="chevronDown" />
            Move down
            <MenuShortcut>{isMac ? "⌥↓" : "Alt+↓"}</MenuShortcut>
          </MenuItem>
        </>
      )}
      <MenuSeparator />
      <MenuItem onSelect={choose(() => actions.remove(item.id))}>
        <DesktopIcon name="delete" />
        {folder ? "Delete folder" : "Delete bookmark"}
      </MenuItem>
    </>
  )
}

function NameField({
  item,
  lead,
  longest,
  onDone,
}: {
  item: BookmarkItem
  lead: ReactNode
  longest: number
  onDone: (id: string, name: string | null) => void
}) {
  const field = useRef<HTMLInputElement>(null)
  const done = useRef(false)
  const end = (name: string | null) => {
    if (done.current) return
    done.current = true
    onDone(item.id, name)
  }
  useEffect(() => {
    done.current = false
    field.current?.focus()
    field.current?.select()
    field.current?.scrollIntoView({ block: "nearest" })
  }, [])
  return (
    <div className="project-bookmarks-naming">
      <span className="desktop-list-row-leading">{lead}</span>
      <Input
        ref={field}
        aria-label={isBookmark(item) ? "Bookmark name" : "Folder name"}
        defaultValue={item.name}
        maxLength={longest}
        autoComplete="off"
        spellCheck={false}
        onKeyDown={(event) => {
          if (composing(event)) return
          if (event.key === "Enter") end(event.currentTarget.value)
          else if (event.key === "Escape") end(null)
          else return
          event.preventDefault()
          event.stopPropagation()
        }}
        onBlur={(event) => end(event.currentTarget.value)}
      />
    </div>
  )
}

function DeleteFolderDialog({
  name,
  count,
  onClose,
  onDelete,
}: {
  name: string
  count: number
  onClose: () => void
  onDelete: () => void
}) {
  return (
    <Dialog
      open
      size="sm"
      title={`Delete “${name}”?`}
      description={
        count === 0
          ? "The folders in it are deleted too."
          : `Everything in it is deleted too: ${bookmarksCounted(count)}.`
      }
      showCloseButton={false}
      onOpenChange={(open) => {
        if (!open) onClose()
      }}
      footer={
        <>
          <Button variant="tinted" onClick={onClose}>
            Cancel
          </Button>
          <Button variant="destructive" onClick={onDelete}>
            Delete folder
          </Button>
        </>
      }
    />
  )
}
