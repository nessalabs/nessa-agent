import {
  useId,
  useLayoutEffect,
  useRef,
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { DesktopIcon } from "../../ui/icons"
import {
  besideRow,
  chosenFolder,
  listedAt,
  listingKey,
  openFrom,
  outward,
  parentOf,
  pickIn,
  refusalNotes,
  selectedIn,
  shownFolder,
  visit,
  type FolderEntry,
  type FolderRefusal,
} from "../model/folder-view"
import { EntryGlyph } from "./folder-glyph"
import { NewFolderName } from "./new-folder-name"
import type { FolderViewHeld } from "./use-folder-view"

export type FolderLayout = "icons" | "list" | "columns"

const kindOf = ({ folder, repository }: FolderEntry) =>
  repository ? "Git repository" : folder ? "Folder" : "File"

export function FolderRows({
  area,
  view,
  connected,
  layout,
  dayLabel,
  onChoose,
}: {
  area: RefObject<HTMLDivElement | null>
  view: FolderViewHeld
  connected: boolean
  layout: FolderLayout
  dayLabel: (ms: number) => string
  onChoose: () => void
}) {
  const id = useId()
  const { spot, listings, fresh, found, words, places } = view
  const searching = words.trim() !== ""
  const naming = fresh !== null
  const chosen = spot === null || naming ? null : chosenFolder(spot)

  useLayoutEffect(() => {
    const box = area.current
    if (!box) return
    if (layout === "columns" && !searching) box.scrollLeft = box.scrollWidth
    box.querySelector("[data-chosen]")?.scrollIntoView({
      block: "nearest",
      inline: "nearest",
    })
  }, [area, chosen, layout, searching, listings, naming])

  const lastNaming = useRef(naming)
  useLayoutEffect(() => {
    if (lastNaming.current && !naming) area.current?.focus()
    lastNaming.current = naming
  }, [area, naming])

  const refused = (why: FolderRefusal): ReactNode => (
    <div className="folder-refused" role="status">
      <p>{refusalNotes[why]}</p>
      {why === "notSupported" || why === "notConnected" ? null : (
        <Button variant="secondary" size="sm" onClick={view.again}>
          Try again
        </Button>
      )}
    </div>
  )

  const row = (parent: string, entry: FolderEntry, extra?: ReactNode) => {
    const open = layout === "columns" && !searching
    const last = entry.path === chosen
    const along = open && spot !== null && spot.columns.includes(entry.path)
    const take = () => {
      if (!entry.folder) return
      view.move((now) =>
        open ? openFrom(now, parent, entry) : pickIn(now, parent, entry),
      )
    }
    return (
      <li
        key={entry.path}
        id={last ? `${id}-chosen` : undefined}
        role="option"
        aria-selected={last}
        aria-disabled={!entry.folder || undefined}
        data-along={along || undefined}
        data-chosen={last || undefined}
        title={entry.name}
        onPointerDown={(event) => {
          if (event.button === 0) take()
        }}
        onClick={(event) => {
          if (event.detail === 0) take()
        }}
        onDoubleClick={() => {
          if (!entry.folder) return
          view.setWords("")
          view.move((now) =>
            searching
              ? visit(now, view.machineId, entry.path)
              : openFrom(now, parent, entry),
          )
        }}
      >
        <EntryGlyph
          folder={entry.folder}
          size={layout === "icons" && !searching ? 64 : 16}
        />
        <span className="folder-name">{entry.name}</span>
        {extra}
      </li>
    )
  }

  const namingRow = (parent: string) =>
    fresh?.parent === parent ? (
      <li key="new" data-chosen="" role="option" aria-selected="true">
        <EntryGlyph folder size={layout === "icons" ? 64 : 16} />
        <NewFolderName
          fresh={fresh}
          onName={view.nameFolder}
          onDone={(enter) => void view.settle(enter)}
          onDrop={view.dropFolder}
        />
      </li>
    ) : null

  const inside = (path: string, extra?: (entry: FolderEntry) => ReactNode) => {
    if (spot === null) return null
    const listed = listings.get(listingKey(spot.machineId, path))
    if (listed === undefined || listed.kind === "loading") return null
    if (listed.kind === "refused") return refused(listed.why)
    const { entries, more } = listed.listing
    const own = namingRow(path)
    const before = fresh?.name.toLowerCase() ?? ""
    const at = own
      ? entries.findIndex(({ name }) => name.toLowerCase() > before)
      : entries.length
    const cut = at < 0 ? entries.length : at
    const rows = entries.map((entry) => row(path, entry, extra?.(entry)))
    return (
      <>
        {rows.slice(0, cut)}
        {own}
        {rows.slice(cut)}
        {entries.length === 0 && !own ? (
          <li className="folder-none" role="presentation">
            Nothing in here
          </li>
        ) : null}
        {more ? (
          <li className="folder-none" role="presentation">
            Only the first {entries.length.toLocaleString("en-US")} are shown
          </li>
        ) : null}
      </>
    )
  }

  const onKeyDown = (event: KeyboardEvent) => {
    if ((event.target as Element).tagName === "INPUT" || spot === null) return
    if (event.metaKey || event.ctrlKey || event.altKey) return
    const { key } = event
    if (key === "ArrowDown" || key === "ArrowUp") {
      const move = key === "ArrowDown" ? "down" : "up"
      const { parent, path } = selectedIn(spot, layout === "columns")
      const entries = searching
        ? found?.kind === "found"
          ? found.entries
          : []
        : (listedAt(listings, spot.machineId, parent)?.entries ?? [])
      const next = besideRow(entries, searching ? chosen : path, move)
      if (next)
        view.move((now) =>
          layout === "columns" && !searching
            ? openFrom(now, parent, next)
            : pickIn(now, searching ? parentOf(next) : parent, next),
        )
    } else if (key === "ArrowRight" && layout === "columns" && !searching) {
      const parent = shownFolder(spot)
      const listing = listedAt(listings, spot.machineId, parent)
      const first = listing && besideRow(listing.entries, null, "down")
      if (first) view.move((now) => openFrom(now, parent, first))
    } else if (key === "ArrowLeft" && layout === "columns" && !searching) {
      view.move((now) => outward(now))
    } else if (key === "/" || key === "~") {
      view.startPath(key)
    } else if (key === "Enter" && event.target === area.current) onChoose()
    else return
    event.preventDefault()
  }

  const listRow = (entry: FolderEntry) => (
    <>
      <small>{entry.changedAtMs === undefined ? "" : dayLabel(entry.changedAtMs)}</small>
      <small>{kindOf(entry)}</small>
    </>
  )
  const label = spot === null ? "Folders" : shownFolder(spot)

  return (
    <div
      ref={area}
      className="folder-area"
      data-layout={searching ? "list" : layout}
      data-folder-area=""
      tabIndex={0}
      role="group"
      aria-label="Folders"
      aria-activedescendant={chosen === null ? undefined : `${id}-chosen`}
      onKeyDown={onKeyDown}
    >
      {!connected ? (
        refused("notConnected")
      ) : places.kind === "refused" ? (
        refused(places.why)
      ) : searching ? (
        <Results view={view} row={row} refused={refused} />
      ) : spot === null ? null : layout === "columns" ? (
        spot.columns.map((path) => (
          <ul key={path} className="folder-column" role="listbox" aria-label={path}>
            {inside(path, (entry) =>
              entry.folder ? <DesktopIcon name="chevronRight" size={12} /> : null,
            )}
          </ul>
        ))
      ) : layout === "list" ? (
        <>
          <div className="folder-heads" aria-hidden="true">
            <span>Name</span>
            <span>Changed</span>
            <span>Kind</span>
          </div>
          <ul className="folder-list" role="listbox" aria-label={label}>
            {inside(shownFolder(spot), listRow)}
          </ul>
        </>
      ) : (
        <ul className="folder-icons" role="listbox" aria-label={label}>
          {inside(shownFolder(spot))}
        </ul>
      )}
    </div>
  )
}

function Results({
  view: { found },
  row,
  refused,
}: {
  view: FolderViewHeld
  row: (parent: string, entry: FolderEntry, extra?: ReactNode) => ReactNode
  refused: (why: FolderRefusal) => ReactNode
}) {
  if (found?.kind === "refused") return refused(found.why)
  const shown = found?.kind === "found" ? found : (found?.last ?? null)
  if (shown === null) return null
  return (
    <ul className="folder-list" role="listbox" aria-label="Found">
      {shown.entries.map((entry) => {
        const parent = parentOf(entry)
        return row(parent, entry, <small>{parent}</small>)
      })}
      {shown.entries.length === 0 ? (
        <li className="folder-none" role="presentation">
          Nothing by that name{shown.more ? " so far" : ""}
        </li>
      ) : shown.more ? (
        <li className="folder-none" role="presentation">
          There may be more. A longer name finds fewer.
        </li>
      ) : null}
    </ul>
  )
}
