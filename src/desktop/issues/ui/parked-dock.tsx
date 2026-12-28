import { type CSSProperties, useEffect, useRef, useState } from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import { createPortal } from "react-dom"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { tooltip } from "../../ui/tooltip"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { unparkTab } from "../adapters/store/project-tabs-commands"
import { issuesActions } from "../adapters/store/issues-store"
import { type ParkedTab, type Parking, frontParked } from "../model/parked-tabs"
import { type ParkDrag, dragToZone, useParkDrag } from "./parked-drag"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import { hostOf } from "./tab-ids"
import { useTabLabel } from "./tab-label"
import { caretAt } from "./tab-panes-menu"

const dockFaces = 3

function faceGroups(parked: readonly ParkedTab[]) {
  const groups = new Map<string, { each: ParkedTab; keys: string[]; size: number }>()
  for (const each of [...parked].reverse()) {
    const id =
      each.tab.kind === "browser"
        ? `web:${hostOf(each.tab.url) ?? each.tab.url}`
        : each.key
    const group = groups.get(id)
    if (group)
      groups.set(id, { ...group, keys: [...group.keys, each.key], size: group.size + 1 })
    else groups.set(id, { each, keys: [each.key], size: 1 })
  }
  return [...groups.values()]
}

export function ParkedDock({
  project,
  parking,
  favicons,
}: {
  project: string
  parking: Parking
  favicons: ReadonlyMap<string, string | null>
}) {
  const drag = useParkDrag()
  const [listOpen, setListOpen] = useState(false)
  const ordered = [...parking.parked].reverse()
  const [query, setQuery] = useState("")
  const pill = useRef<HTMLButtonElement>(null)
  const at = listOpen ? pill.current?.getBoundingClientRect() : undefined
  const parkingTab = drag.kind !== "idle" && drag.kind !== "chip"
  const count = parking.parked.length
  const shownParked = frontParked(parking)
  const faces = faceGroups(
    parking.parked.filter((each) => each.key !== shownParked?.key),
  ).slice(0, dockFaces)
  if (count === 0 && listOpen) setListOpen(false)
  useEffect(() => {
    if (!listOpen) {
      setQuery("")
      return
    }
    const away = (event: PointerEvent) => {
      if (!(event.target as HTMLElement).closest(".project-park")) setListOpen(false)
    }
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") setListOpen(false)
    }
    window.addEventListener("pointerdown", away)
    window.addEventListener("keydown", escape)
    return () => {
      window.removeEventListener("pointerdown", away)
      window.removeEventListener("keydown", escape)
    }
  }, [listOpen])
  return (
    <div
      className="project-park"
      data-park-zone=""
      data-over={(parkingTab && drag.kind !== "landing" && drag.over) || undefined}
      data-landing={drag.kind === "landing" || undefined}
      data-dragging={parkingTab || undefined}
      aria-label="Parked"
    >
      {count > 0 && !parkingTab ? (
        <button
          ref={pill}
          type="button"
          className="project-park-pill"
          aria-haspopup="dialog"
          aria-expanded={listOpen}
          aria-label={`${count} parked`}
          data-selected={parking.front !== null || undefined}
          onClick={() => setListOpen(!listOpen)}
        >
          {shownParked ? (
            <ParkedFace
              each={shownParked}
              favicon={favicons.get(shownParked.tab.id)}
              selected
            />
          ) : null}
          {shownParked ? (
            <ParkedFrontLabel
              each={shownParked}
              favicon={favicons.get(shownParked.tab.id)}
            />
          ) : null}
          <span className="project-park-faces" data-tucked={shownParked ? "" : undefined}>
            {faces.map(({ each }) => (
              <ParkedFace
                key={each.key}
                each={each}
                favicon={favicons.get(each.tab.id)}
                selected={false}
              />
            ))}
          </span>
          <span className="project-park-count">{count}</span>
        </button>
      ) : null}
      {listOpen && at ? (
        <PopoverSurface
          className="project-park-menu pointed-caret"
          data-cover="park-menu"
          role="dialog"
          aria-label="Parked"
          style={caretAt(at, Math.max(8, at.right - 300))}
        >
          <div className="project-park-menu-head">
            <p className="project-park-menu-title">Parked</p>
          </div>
          {count > dockFaces ? (
            <SearchField
              className="project-park-search"
              placeholder="Search"
              aria-label="Search parked"
              value={query}
              autoFocus
              onValueChange={setQuery}
            />
          ) : null}
          <div className="project-park-rows" role="list">
            {ordered.map((each) => (
              <ParkedRow
                key={each.key}
                last={each.key === ordered[0]?.key && parking.front !== each.key}
                project={project}
                each={each}
                query={query}
                selected={parking.front === each.key}
                favicon={favicons.get(each.tab.id)}
                onPicked={() => setListOpen(false)}
              />
            ))}
          </div>
        </PopoverSurface>
      ) : null}
      {parkingTab ? (
        <span className="project-park-hint">
          <DesktopIcon name="add" size={12} />
          Park
        </span>
      ) : null}
      {drag.kind !== "idle" &&
      drag.kind !== "pane" &&
      !(drag.kind === "tab" && (drag.reordering || drag.carded))
        ? createPortal(
            <div
              className="project-park-ghost"
              data-landing={drag.kind === "landing" || undefined}
              style={ghostStyle(drag)}
            >
              {drag.label}
            </div>,
            document.body,
          )
        : null}
    </div>
  )
}

const ghostHalf = 104

function ghostStyle(drag: Exclude<ParkDrag, { kind: "idle" }>): CSSProperties {
  const x = Math.min(Math.max(drag.x, ghostHalf + 8), window.innerWidth - ghostHalf - 8)
  const y = Math.max(drag.y + 22, 24)
  if (drag.kind !== "landing") return { left: x, top: y }
  return {
    left: x,
    top: y,
    "--land-x": `${drag.toX - x}px`,
    "--land-y": `${drag.toY - y}px`,
  } as CSSProperties
}

function useParkedFacts(each: ParkedTab, favicon: string | null | undefined) {
  const label = useTabLabel(each.project, each.tab, favicon)
  const working = useWorkspaceSelector((root) =>
    each.tab.kind === "chat" && Object.hasOwn(root.workspace.sessions, each.tab.sessionId)
      ? root.workspace.sessions[each.tab.sessionId]?.status === "running"
      : false,
  )
  const projectName = useWorkspaceSelector(
    (root) => root.workspace.channels.find((c) => c.id === each.project)?.name ?? "",
  )
  const detail =
    each.tab.kind === "browser"
      ? (hostOf(each.tab.url) ?? each.tab.url)
      : each.tab.kind === "chat"
        ? "Chat"
        : each.tab.kind === "terminal"
          ? "Terminal"
          : label.text
  return { label, working, projectName, detail }
}

function ParkedFrontLabel({
  each,
  favicon,
}: {
  each: ParkedTab
  favicon: string | null | undefined
}) {
  const { label } = useParkedFacts(each, favicon)
  return <span className="project-park-front">{label.text}</span>
}

function ParkedFace({
  each,
  favicon,
  selected,
}: {
  each: ParkedTab
  favicon: string | null | undefined
  selected: boolean
}) {
  const { label, working } = useParkedFacts(each, favicon)
  return (
    <span
      className="project-park-face"
      data-working={working || undefined}
      data-selected={selected || undefined}
    >
      {label.icon}
    </span>
  )
}

function ParkedRow({
  project,
  each,
  last,
  query,
  selected,
  favicon,
  onPicked,
}: {
  project: string
  each: ParkedTab
  last: boolean
  query: string
  selected: boolean
  favicon: string | null | undefined
  onPicked: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const { label, working, projectName, detail } = useParkedFacts(each, favicon)
  const needle = query.trim().toLowerCase()
  if (
    needle &&
    ![label.text, detail, projectName].some((t) => t.toLowerCase().includes(needle))
  )
    return null
  return (
    <div
      className="project-park-row"
      role="listitem"
      data-selected={selected || undefined}
      onPointerDown={(event) =>
        dragToZone(event, {
          kind: "chip",
          label: label.text,
          zone: ".project-tabs-list, .project-tabs .issues-add",
          onDrop: () => {
            onPicked()
            dispatch(unparkTab(project, each.key))
          },
        })
      }
    >
      <button
        type="button"
        className="project-park-row-open"
        onClick={() => {
          dispatch(
            selected
              ? issuesActions.parkedHidden()
              : issuesActions.parkedShown({ key: each.key }),
          )
          onPicked()
        }}
      >
        <span className="project-park-tile">
          <span className="project-park-icon">{label.icon}</span>
        </span>
        <span className="project-park-row-text">
          <span className="project-park-row-title">{label.text}</span>
          <span className="project-park-row-line">
            {[last ? "Last open" : null, detail !== label.text ? detail : null]
              .filter(Boolean)
              .join(" · ")}
          </span>
        </span>
        {working ? <span className="project-park-live" aria-label="Working" /> : null}
      </button>
      <button
        type="button"
        className="project-park-move"
        aria-label={`Move ${label.text} to tabs`}
        {...tooltip("Move to tabs")}
        onClick={() => {
          onPicked()
          dispatch(unparkTab(project, each.key))
        }}
      >
        <DesktopIcon name="newTab" size={12} />
      </button>
      <button
        type="button"
        className="project-park-close"
        aria-label={`Close ${label.text}`}
        onClick={() => dispatch(issuesActions.parkedClosed({ key: each.key }))}
      >
        <DesktopIcon name="close" size={10} />
      </button>
    </div>
  )
}
