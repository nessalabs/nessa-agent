import { useRef, type CSSProperties, type KeyboardEvent, type ReactNode } from "react"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import { SidebarFrame, openDecisions } from "../../workspace"
import { openChannelCreation, showContent } from "../../workspace/adapters/store/commands"
import { IconButton } from "../../ui/icon-button"
import { tooltip } from "../../ui/tooltip"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import {
  selectChannels,
  selectWaitingDecisions,
} from "../../workspace/adapters/store/selectors"
import { useRowFocusKept } from "../../workspace/ui/row-focus"
import { ChannelSettingsButton } from "../../workspace/ui/channel-settings/channel-settings"
import { projectCounts } from "../model/every-project"
import {
  issuesActions,
  selectIssuesShown,
  type IssuesShown,
  type IssuesState,
} from "../adapters/store/issues-store"
import { showLead, showProject } from "../adapters/store/project-tabs-commands"
import { PlaceGlyph, type PlaceGlyphName } from "./issue-glyphs"
import { EveryProjectFeeds, useEveryCopies, useProjectOf } from "./every-project"
import "./issues-sidebar.css"

type Place = "tasks" | { project: string }

function placeOf(shown: IssuesShown): Place | null {
  if (shown.kind === "all" || shown.kind === "page") return "tasks"
  if (shown.kind === "project") return { project: shown.project }
  return null
}

function isPlace(current: Place | null, place: Place): boolean {
  if (current === null) return false
  if (typeof place === "string") return current === place
  return typeof current !== "string" && current.project === place.project
}

function focusComposer(frames = 12) {
  const field = document.querySelector<HTMLTextAreaElement>(
    ".project-chat [data-pane-focused] .desktop-composer textarea",
  )
  if (field) {
    field.focus()
    return
  }
  if (frames > 0) requestAnimationFrame(() => focusComposer(frames - 1))
}

export function IssuesSidebar({ open }: { open: boolean }) {
  const dispatch = useWorkspaceDispatch()
  const shown = useWorkspaceSelector((state) =>
    selectIssuesShown(state as unknown as { issues: IssuesState }),
  )
  const channels = useWorkspaceSelector(selectChannels)
  const needs = useWorkspaceSelector(selectWaitingDecisions).length
  const copies = useEveryCopies()
  const counts = projectCounts(copies, useProjectOf())
  const current = placeOf(shown)
  const tree = useRef<HTMLDivElement>(null)
  useRowFocusKept(tree, "[data-row]")
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const rows = [...(tree.current?.querySelectorAll<HTMLElement>("[data-row]") ?? [])]
    const at = rows.indexOf(document.activeElement as HTMLElement)
    if (at < 0) return
    const to =
      event.key === "ArrowDown"
        ? at + 1
        : event.key === "ArrowUp"
          ? at - 1
          : event.key === "Home"
            ? 0
            : event.key === "End"
              ? rows.length - 1
              : null
    if (to === null) return
    event.preventDefault()
    rows[Math.max(0, Math.min(rows.length - 1, to))]?.focus()
  }
  return (
    <SidebarFrame variant="issues" open={open}>
      <EveryProjectFeeds />
      <div
        ref={tree}
        className="workspace-sidebar-scroll issues-side"
        onKeyDown={onKeyDown}
      >
        <ul className="issues-side-nav" aria-label="Places">
          <PlaceRow
            glyph="issues"
            label="Tasks"
            current={isPlace(current, "tasks")}
            count={counts.known ? String(counts.total) : ""}
            onClick={() => {
              dispatch(showContent({ content: "panes" }))
              dispatch(issuesActions.allShown())
            }}
          />
          {needs > 0 ? (
            <PlaceRow
              glyph="needsYou"
              label="Needs you"
              current={false}
              count={String(needs)}
              countLabel={`${needs} ${needs === 1 ? "waits" : "wait"} on you`}
              tone="ask"
              onClick={() => openDecisions()}
            />
          ) : null}
        </ul>
        <div className="issues-side-head">
          <span id="issues-side-projects">Projects</span>
          <IconButton
            className="issues-side-add"
            icon="add"
            label="New project"
            tone="faint"
            {...tooltip("New project")}
            onClick={() => dispatch(openChannelCreation())}
          />
        </div>
        <ul className="issues-side-nav" aria-labelledby="issues-side-projects">
          {channels.map((channel) => {
            const open = counts.byProject[channel.id]
            return (
              <PlaceRow
                key={channel.id}
                glyph="project"
                label={channel.name}
                current={isPlace(current, { project: channel.id })}
                count={open ? String(open) : ""}
                countLabel={open ? `${open} open` : undefined}
                trailing={
                  <ChannelSettingsButton channelId={channel.id} name={channel.name} />
                }
                onClick={() => {
                  dispatch(showContent({ content: "panes" }))
                  dispatch(showProject(channel.id))
                }}
                onDoubleClick={() => {
                  dispatch(showLead(channel.id))
                  requestAnimationFrame(() => focusComposer())
                }}
              />
            )
          })}
        </ul>
      </div>
    </SidebarFrame>
  )
}

function PlaceRow({
  glyph,
  label,
  current,
  count,
  countLabel,
  tone,
  trailing,
  onClick,
  onDoubleClick,
}: {
  glyph: PlaceGlyphName
  label: string
  current: boolean
  count: string
  countLabel?: string
  tone?: "ask"
  trailing?: ReactNode
  onClick: () => void
  onDoubleClick?: () => void
}): ReactNode {
  return (
    <SidebarMenuItem
      size="xs"
      className="issues-side-row"
      data-row=""
      isActive={current}
      style={{ "--issues-count-chars": count.length } as CSSProperties}
      aria-current={current ? "page" : undefined}
      aria-label={count ? `${label}, ${countLabel ?? count}` : label}
      icon={<PlaceGlyph name={glyph} />}
      badge={
        count ? (
          <span
            className="issues-side-count nessa-count"
            data-tone={tone}
            aria-hidden="true"
          >
            {count}
          </span>
        ) : undefined
      }
      trailing={trailing}
      showTrailingOnHover={trailing !== undefined}
      onClick={onClick}
      onDoubleClick={onDoubleClick}
    >
      {label}
    </SidebarMenuItem>
  )
}
