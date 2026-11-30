import { memo, useRef, type KeyboardEvent as ReactKeyboardEvent } from "react"
import { Kbd } from "@nessa-ui/react/kbd"
import { DesktopIcon } from "../../../ui/icons"
import { IconButton } from "../../../ui/icon-button"
import {
  openBeside,
  openChannel,
  openChannelCreation,
  toggleChannel,
  toggleSection,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectChannelIdsIn,
  selectChannelMaking,
  selectGateway,
  selectSectionCollapsed,
  selectSections,
} from "../../adapters/store/selectors"
import { gatewayStatusLabel } from "../../model/gateway-id"
import { useBesideKey } from "../session-actions"
import { contextMenuFromKey } from "../../adapters/dom/context-menu-key"
import { IdentityFooter } from "../chrome/identity-footer"
import type { EdgePeekControls } from "../../../adapters/use-edge-peek"
import { useSidebarPeek, useWorkspaceFrame } from "../workspace-frame"
import { ChannelBranch } from "./channel-branch"
import { ChannelRow } from "./channel-row"
import "./source-list.css"
import { tooltip } from "../../../ui/tooltip"
import { OverviewRow } from "./overview-row"
import { PinnedOutputs } from "./pinned-outputs"
import { useRowFocusKept } from "../row-focus"
import {
  slidingGuards,
  useFocusLeavesOnFold,
  useParkedAfterSlide,
} from "../../adapters/dom/parked"

/**
 * The sidebar's source list: sections of channels on a glass pane, with the
 * window's identity at its foot. `channels` is the sidebar beside a session
 * list — the Agents overview's entry, then channels to choose from. `tree`
 * stands alone — search, the Agents overview's entry, then channels that
 * disclose their sessions inline. Window actions live in the shared top bar.
 */
/** The peek's holders that only say the pointer or focus has left. */
function departures(peek: EdgePeekControls | null) {
  if (!peek) return {}
  const { onPointerLeave, onBlur } = peek.holders
  return { onPointerLeave, onBlur }
}

export const SourceList = memo(function SourceList({
  variant,
  open,
}: {
  variant: "channels" | "tree"
  /**
   * Whether the sidebar is painted. A pane column paints this with the new
   * boxes (`usePaintedWithPanes`), so the list does not read the store's
   * drawn bit and fold in the click.
   */
  open: boolean
}) {
  const sections = useWorkspaceSelector(selectSections)
  const treeRef = useRef<HTMLElement>(null)
  useRowFocusKept(treeRef, "[data-row]")
  const dispatch = useWorkspaceDispatch()
  const besideKey = useBesideKey()
  const peek = useSidebarPeek()
  const revealed = peek !== null && peek.shown && !peek.handingOff
  // Folded, it is only there while revealed from the window's edge. It is
  // out of reach once it has slid away (`parked.ts`).
  const away = !open && !revealed
  const asideRef = useRef<HTMLElement>(null)
  const parked = useParkedAfterSlide(asideRef, away)
  useFocusLeavesOnFold(asideRef, away)

  // Arrow keys walk the tree's visible rows; right and left unfold and fold.
  const onTreeKeyDown = (event: ReactKeyboardEvent<HTMLElement>) => {
    const tree = treeRef.current
    if (!tree || contextMenuFromKey(event)) return
    const rows = [...tree.querySelectorAll<HTMLElement>("[data-row]")]
    const index = rows.indexOf(document.activeElement as HTMLElement)
    if (index < 0) return
    const row = rows[index]
    const move = (to: number) => {
      event.preventDefault()
      rows[Math.max(0, Math.min(rows.length - 1, to))]?.focus()
    }
    if (event.key === "ArrowDown") move(index + 1)
    else if (event.key === "ArrowUp") move(index - 1)
    else if (event.key === "Home") move(0)
    else if (event.key === "End") move(rows.length - 1)
    else if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
      const opening = event.key === "ArrowRight"
      const expanded = row.getAttribute("aria-expanded") === "true"
      const { channel, section, parent } = row.dataset
      if (channel) {
        event.preventDefault()
        if (opening === expanded) move(index + (opening ? 1 : 0))
        else dispatch(toggleChannel({ channelId: channel, open: opening }))
      } else if (section) {
        event.preventDefault()
        if (opening !== expanded) dispatch(toggleSection({ sectionId: section }))
      } else if (!opening && parent) {
        event.preventDefault()
        rows.find((candidate) => candidate.dataset.channel === parent)?.focus()
      }
    } else if (event.key === "Enter" && besideKey.asks(event)) {
      event.preventDefault()
      const { sessionRow, channel } = row.dataset
      if (sessionRow) dispatch(openBeside({ sessionId: sessionRow }))
      else if (channel) dispatch(openChannel({ channelId: channel, beside: true }))
    }
  }

  return (
    <aside
      ref={asideRef}
      id="workspace-sidebar"
      className="workspace-sidebar"
      data-variant={variant}
      // Slides, by transform, when the side rail opens or closes beside it.
      data-flip="slide"
      data-flip-id="sidebar"
      aria-label="Sidebar"
      inert={parked}
      data-parked={parked || undefined}
      aria-hidden={away || undefined}
      // Its reach has one owner at a time: the peek's holders while revealed,
      // the guards while it slides away, `inert` once parked. Folded, the
      // peek still hears the pointer and focus leave it, which is how a
      // dismissed reveal stops being held (`use-edge-peek.ts`).
      {...(away
        ? { ...slidingGuards(!parked), ...departures(peek) }
        : open
          ? {}
          : peek?.holders)}
    >
      <div className="workspace-sidebar-scroll">
        {variant === "channels" ? <ChannelsTop /> : <TreeTop />}
        <nav
          ref={treeRef}
          aria-label="Channels"
          onKeyDown={variant === "tree" ? onTreeKeyDown : undefined}
        >
          {sections.map((section) => (
            <SourceSection
              key={section.id}
              sectionId={section.id}
              name={section.name}
              gatewayId={section.gatewayId}
              variant={variant}
            />
          ))}
        </nav>
      </div>
      <IdentityFooter />
    </aside>
  )
})

/** The Agents overview's entry, above the channels of a sidebar beside a session list. */
function ChannelsTop() {
  return (
    <div className="workspace-smart">
      <OverviewRow />
      <PinnedOutputs />
    </div>
  )
}

/** Search, which opens the quick switcher, and the Agents overview's entry. */
function TreeTop() {
  const frame = useWorkspaceFrame()
  const shortcut = frame.shortcut("switcher")
  return (
    <>
      <button
        type="button"
        className="workspace-search-button"
        onClick={() => frame.openSwitcher("open")}
      >
        <DesktopIcon name="search" />
        <span>Search</span>
        {shortcut ? <Kbd>{shortcut}</Kbd> : null}
      </button>
      <OverviewRow />
      <PinnedOutputs />
    </>
  )
}

const SourceSection = memo(function SourceSection({
  sectionId,
  name,
  gatewayId,
  variant,
}: {
  sectionId: string
  name: string
  gatewayId?: string
  variant: "channels" | "tree"
}) {
  const dispatch = useWorkspaceDispatch()
  const collapsed = useWorkspaceSelector((state) =>
    selectSectionCollapsed(state, sectionId),
  )
  const channelIds = useWorkspaceSelector((state) => selectChannelIdsIn(state, sectionId))
  const { creatable } = useWorkspaceSelector(selectChannelMaking)
  const gateway = useWorkspaceSelector((state) =>
    gatewayId ? selectGateway(state, gatewayId) : undefined,
  )
  const statusNote =
    gateway && !gateway.isLocal && gateway.status !== "connected"
      ? gatewayStatusLabel(gateway.status)
      : null
  return (
    <section className="workspace-section" data-collapsed={collapsed || undefined}>
      <div className="workspace-section-head">
        <button
          type="button"
          className="workspace-section-toggle"
          data-row="section"
          data-section={sectionId}
          aria-expanded={!collapsed}
          onClick={() => dispatch(toggleSection({ sectionId }))}
        >
          <span>{name}</span>
          {statusNote ? (
            <span className="workspace-section-status" data-status={gateway?.status}>
              {statusNote}
            </span>
          ) : null}
          <DesktopIcon name="chevronRight" />
        </button>
        {creatable ? (
          <IconButton
            className="workspace-section-add"
            icon="add"
            label={`Add channel to ${name}`}
            tone="faint"
            {...tooltip(
              statusNote
                ? `${name} is ${statusNote.toLowerCase()}`
                : `Add channel to ${name}`,
            )}
            disabled={statusNote !== null}
            onClick={() => dispatch(openChannelCreation(gatewayId))}
          />
        ) : variant === "channels" ? (
          // This window cannot make channels; the control shows where it would be.
          <IconButton
            className="workspace-section-add"
            icon="add"
            label={`Add channel to ${name}`}
            tone="faint"
            {...tooltip("Adding channels isn’t available here")}
            disabled
          />
        ) : null}
      </div>
      {collapsed ? null : (
        <div className="workspace-section-body">
          <ul role="list" className={variant === "tree" ? "workspace-rise" : undefined}>
            {channelIds.map((channelId) =>
              variant === "tree" ? (
                <ChannelBranch key={channelId} channelId={channelId} />
              ) : (
                <ChannelRow key={channelId} channelId={channelId} />
              ),
            )}
          </ul>
        </div>
      )}
    </section>
  )
})
