import { type ReactNode, useRef, useState } from "react"
import { chatCard } from "../../chat-card/model/chat-card-mark"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { IconButton } from "../../ui/icon-button"
import { tooltip } from "../../ui/tooltip"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { pageTabOf } from "../adapters/store/places-slice"
import { panesOf } from "../../split-panes/model/pane-layout"
import { viewTitle } from "../../installed-apps/model/app-views"
import { usePaneViews } from "../../workspace/ui/app-content"
import { paneItemOf } from "../../workspace/model/pane-item"
import { ChatSign } from "../../workspace/ui/chrome/chat-sign"
import type { WithIssues } from "./issues-selector"

import { PaneStack, useTabLayout } from "./tab-faces"
import { cardId, hostOf, panelId, tabId } from "./tab-ids"
import { TabPanesMenu } from "./tab-panes-menu"

export function TabButton({
  project,
  id,
  selected,
  fresh = false,
  label,
  icon,
  audible = false,
  described = false,
  agent = false,
  privateTab = false,
  holdsPanes = false,
  chatId,
  dragItem,
  onSelect,
  onClose,
  onDragStart,
  closeChord,
  onHover,
  onUnhover,
}: {
  project: string
  onDragStart?: (event: React.PointerEvent<HTMLDivElement>) => void
  id: string
  selected: boolean
  fresh?: boolean
  label: string
  icon: ReactNode
  audible?: boolean
  described?: boolean
  agent?: boolean
  privateTab?: boolean
  holdsPanes?: boolean
  chatId?: string
  dragItem?: string
  onSelect: (id: string) => void
  onClose?: (id: string) => void
  closeChord?: string
  onHover?: (id: string) => void
  onUnhover?: () => void
}) {
  const layout = useTabLayout(project, id, holdsPanes)
  const paneCount = layout ? panesOf(layout).length : 0
  const stackIcon = useRef<HTMLButtonElement>(null)
  const [panesAt, setPanesAt] = useState<DOMRect | null>(null)
  const views = usePaneViews()
  const focusedTitle = useWorkspaceSelector((root) => {
    if (!layout || paneCount < 2) return null
    const pane = panesOf(layout).find((each) => each.key === layout.focused)
    const item = pane ? paneItemOf(pane.item) : null
    if (item?.kind === "terminal") return "Terminal"
    if (item?.kind === "app") return viewTitle(views, item.app)
    if (item?.kind === "page") {
      const page = pageTabOf((root as unknown as WithIssues).issues.places, item.pageId)
      return page ? (page.title ?? hostOf(page.url) ?? "Browser") : null
    }
    if (item?.kind !== "session") return null
    return Object.hasOwn(root.workspace.sessions, item.sessionId)
      ? (root.workspace.sessions[item.sessionId]?.title ?? null)
      : "New chat"
  })
  const shownLabel = focusedTitle ?? label
  return (
    <div
      role="tab"
      id={tabId(project, id)}
      tabIndex={selected ? 0 : -1}
      aria-selected={selected}
      aria-controls={selected ? panelId(project) : undefined}
      aria-keyshortcuts={
        [onClose ? "Delete" : "", paneCount > 1 ? "ArrowDown" : ""]
          .filter(Boolean)
          .join(" ") || undefined
      }
      className="project-tab"
      data-tab={id}
      data-drag-item={dragItem}
      data-fresh={fresh || undefined}
      data-audible={audible || undefined}
      data-agent={agent ? "active" : undefined}
      data-private={privateTab || undefined}
      title={onHover || chatId ? undefined : shownLabel}
      {...(chatId ? chatCard(chatId, "under") : {})}
      aria-describedby={described ? cardId(project, id) : undefined}
      onPointerEnter={onHover ? () => onHover(id) : undefined}
      onPointerLeave={onUnhover}
      onPointerDown={onDragStart}
      onClick={() => onSelect(id)}
      onAuxClick={(event) => {
        if (event.button === 1 && onClose) onClose(id)
      }}
      onKeyDown={(event) => {
        if (event.target !== event.currentTarget) return
        if (event.key === "Enter" || event.key === " ") {
          event.preventDefault()
          onSelect(id)
        } else if ((event.key === "Delete" || event.key === "Backspace") && onClose) {
          event.preventDefault()
          onClose(id)
        } else if (event.key === "ArrowDown" && paneCount > 1) {
          event.preventDefault()
          setPanesAt(stackIcon.current?.getBoundingClientRect() ?? null)
        }
      }}
    >
      {paneCount > 1 ? (
        <button
          ref={stackIcon}
          type="button"
          className="project-tab-icon"
          data-stacked={Math.min(paneCount, 3)}
          aria-label={`${paneCount} side by side`}
          aria-haspopup="dialog"
          aria-expanded={panesAt !== null}
          tabIndex={selected ? 0 : -1}
          {...tooltip(`${paneCount} side by side`)}
          onPointerDown={(event) => event.stopPropagation()}
          onClick={(event) => {
            event.stopPropagation()
            setPanesAt(
              panesAt ? null : (stackIcon.current?.getBoundingClientRect() ?? null),
            )
          }}
        >
          {layout ? <PaneStack layout={layout} /> : icon}
        </button>
      ) : (
        <span className="project-tab-icon">{icon}</span>
      )}
      {panesAt && layout ? (
        <TabPanesMenu
          title="In this tab"
          layout={layout}
          at={panesAt}
          selected={selected}
          onSelectTab={() => onSelect(id)}
          onDone={() => setPanesAt(null)}
        />
      ) : null}
      <span className="project-tab-label">{shownLabel}</span>
      {chatId ? <ChatSign sessionId={chatId} className="project-tab-sound" /> : null}
      {audible ? (
        <DesktopIcon
          name="speaker"
          className="project-tab-sound"
          aria-label="Playing sound"
        />
      ) : null}
      {onClose ? (
        <IconButton
          icon="close"
          size="tab"
          className="project-tab-close"
          label="Close tab"
          shortcut={closeChord}
          aria-label={`Close ${label}`}
          tabIndex={-1}
          onClick={(event) => {
            event.stopPropagation()
            onClose(id)
          }}
        />
      ) : null}
    </div>
  )
}
