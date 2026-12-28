import { useEffect, useState } from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import { createPortal } from "react-dom"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { pageTabOf } from "../adapters/store/places-slice"
import { type PaneLayout, panesOf } from "../../split-panes/model/pane-layout"
import { viewTitle } from "../../installed-apps/model/app-views"
import { usePaneViews } from "../../workspace/ui/app-content"
import { paneItemOf } from "../../workspace/model/pane-item"
import { agentForProvider } from "../../model/composer-options"
import { agentChoice } from "../../../onboarding/model/onboarding"
import { workspaceActions } from "../../workspace/adapters/store/slice"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import type { WithIssues } from "./issues-selector"
import { PaneFace } from "./tab-faces"
import { hostOf } from "./tab-ids"
import { withoutPath } from "./tab-label"
import "../../ui/pointed-card.css"

export function caretAt(at: DOMRect, left: number): React.CSSProperties {
  return {
    top: at.bottom + 10,
    left,
    ["--caret-x" as string]: `${at.left + at.width / 2 - left}px`,
  }
}

const statusWords = {
  running: "Working",
  "needs-you": "Needs you",
  idle: "Idle",
} as const

export function TabPanesMenu({
  title,
  layout,
  at,
  selected,
  onSelectTab,
  onDone,
}: {
  title: string
  layout: PaneLayout
  at: DOMRect
  selected: boolean
  onSelectTab: () => void
  onDone: () => void
}) {
  const dispatch = useWorkspaceDispatch()
  const [query, setQuery] = useState("")
  const views = usePaneViews()
  const rows = useWorkspaceSelector(
    (root) =>
      panesOf(layout).map((pane) => {
        const item = paneItemOf(pane.item)
        const workspace = root.workspace
        if (item?.kind === "session") {
          const session = Object.hasOwn(workspace.sessions, item.sessionId)
            ? workspace.sessions[item.sessionId]
            : undefined
          const agent = session ? agentForProvider(session.model.provider) : undefined
          const agentName = agent ? (agentChoice(agent)?.name ?? agent) : null
          return {
            key: pane.key,
            item: pane.item,
            title: session?.title.trim() ? session.title : "New chat",
            detail: session
              ? [agentName, statusWords[session.status]].filter(Boolean).join(" · ")
              : "Not started",
          }
        }
        if (item?.kind === "terminal") {
          const terminal = Object.hasOwn(workspace.terminals, item.terminalId)
            ? workspace.terminals[item.terminalId]
            : undefined
          return {
            key: pane.key,
            item: pane.item,
            title: withoutPath(terminal?.title ?? "") || "Terminal",
            detail: "Terminal",
          }
        }
        if (item?.kind === "app")
          return {
            key: pane.key,
            item: pane.item,
            title: viewTitle(views, item.app),
            detail: "App",
          }
        const places = (root as unknown as WithIssues).issues.places
        const page = item?.kind === "page" ? pageTabOf(places, item.pageId) : null
        const host = page ? hostOf(page.url) : null
        return {
          key: pane.key,
          item: pane.item,
          title: page?.title ?? host ?? "Browser",
          detail: host ?? "",
        }
      }),
    shallowEqualRows,
  )
  useEffect(() => {
    const away = (event: PointerEvent) => {
      if (!(event.target as HTMLElement).closest(".project-tab-panes, .project-tab-icon"))
        onDone()
    }
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key === "Escape") onDone()
    }
    window.addEventListener("pointerdown", away)
    window.addEventListener("keydown", escape)
    return () => {
      window.removeEventListener("pointerdown", away)
      window.removeEventListener("keydown", escape)
    }
  }, [onDone])
  const needle = query.trim().toLowerCase()
  const shown = rows.filter(
    (row) => !needle || `${row.title} ${row.detail}`.toLowerCase().includes(needle),
  )
  return createPortal(
    <PopoverSurface
      className="project-park-menu pointed-caret project-tab-panes"
      data-cover="park-menu"
      role="dialog"
      aria-label={title}
      style={caretAt(at, Math.max(8, at.left - 10))}
      onPointerDown={(event) => event.stopPropagation()}
      onClick={(event) => event.stopPropagation()}
    >
      <div className="project-park-menu-head">
        <p className="project-park-menu-title">{title}</p>
      </div>
      <SearchField
        className="project-park-search"
        placeholder="Search"
        aria-label="Search this tab"
        value={query}
        autoFocus
        onValueChange={setQuery}
      />
      <div className="project-park-rows" role="list">
        {shown.map((row) => (
          <div
            key={row.key}
            className="project-park-row"
            role="listitem"
            data-selected={(selected && layout.focused === row.key) || undefined}
          >
            <button
              type="button"
              className="project-park-row-open"
              onClick={() => {
                if (!selected) onSelectTab()
                dispatch(workspaceActions.focusPane({ pane: row.key }))
                onDone()
              }}
            >
              <span className="project-park-tile">
                <span className="project-park-icon">
                  <PaneFace item={row.item} size={14} />
                </span>
              </span>
              <span className="project-park-row-text">
                <span className="project-park-row-title">{row.title}</span>
                {row.detail ? (
                  <span className="project-park-row-line">{row.detail}</span>
                ) : null}
              </span>
            </button>
          </div>
        ))}
        {shown.length === 0 ? (
          <p className="project-park-empty">Nothing matches</p>
        ) : null}
      </div>
    </PopoverSurface>,
    document.body,
  )
}

function shallowEqualRows(
  a: readonly { key: number; title: string; detail: string }[],
  b: readonly { key: number; title: string; detail: string }[],
): boolean {
  return (
    a.length === b.length &&
    a.every(
      (row, i) =>
        row.key === b[i].key && row.title === b[i].title && row.detail === b[i].detail,
    )
  )
}
