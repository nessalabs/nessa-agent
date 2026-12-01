import { useRef, type CSSProperties, type KeyboardEvent, type ReactNode } from "react"
import { useDispatch } from "react-redux"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import { SidebarFrame, openDecisions } from "../../workspace"
import {
  selectChannel as chooseChannel,
  showContent,
  showOverviewGroup,
} from "../../workspace/adapters/store/commands"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import {
  selectChannels,
  selectRunningCount,
  selectView,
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
import { PlaceGlyph, type PlaceGlyphName } from "./issue-glyphs"
import { EveryProjectFeeds, useEveryCopies, useProjectOf } from "./every-project"
import "./issues-sidebar.css"

type Place = "issues" | "agents" | { project: string }

function placeOf(shown: IssuesShown, channelId: string | null): Place | null {
  if (shown.kind === "agents") return "agents"
  const scope =
    shown.kind === "issues"
      ? shown.scope
      : shown.kind === "page"
        ? (shown.from ?? "project")
        : null
  if (scope === "all") return "issues"
  if (scope === "project" && channelId) return { project: channelId }
  return null
}

function isPlace(current: Place | null, place: Place): boolean {
  if (current === null) return false
  if (typeof place === "string") return current === place
  return typeof current !== "string" && current.project === place.project
}

export function IssuesSidebar({ open }: { open: boolean }) {
  const dispatch = useDispatch()
  const shown = useWorkspaceSelector((state) =>
    selectIssuesShown(state as unknown as { issues: IssuesState }),
  )
  const channelId = useWorkspaceSelector(selectView).channelId
  const channels = useWorkspaceSelector(selectChannels)
  const running = useWorkspaceSelector(selectRunningCount)
  const needs = useWorkspaceSelector(selectWaitingDecisions).length
  const copies = useEveryCopies()
  const counts = projectCounts(copies, useProjectOf())
  const current = placeOf(shown, channelId)
  const tree = useRef<HTMLDivElement>(null)
  useRowFocusKept(tree, "[data-row]")
  const go = (next: IssuesShown) => dispatch(issuesActions.shown(next))
  const overview = () => {
    go({ kind: "agents", filter: "all" })
    dispatch(showOverviewGroup({ group: null }))
    dispatch(showContent({ content: "agents" }))
  }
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
            label="Issues"
            current={isPlace(current, "issues")}
            count={counts.known ? String(counts.total) : ""}
            onClick={() => {
              dispatch(showContent({ content: "panes" }))
              go({ kind: "issues", scope: "all" })
            }}
          />
          <PlaceRow
            glyph="agents"
            label="Agents"
            current={isPlace(current, "agents")}
            count={`${running} running`}
            countLabel={`${running} running`}
            onClick={overview}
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
        <div className="issues-side-head" id="issues-side-projects">
          Projects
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
                  dispatch(chooseChannel({ channelId: channel.id }))
                  go({ kind: "issues", scope: "project" })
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
}: {
  glyph: PlaceGlyphName
  label: string
  current: boolean
  count: string
  countLabel?: string
  tone?: "ask"
  trailing?: ReactNode
  onClick: () => void
}): ReactNode {
  return (
    <SidebarMenuItem
      size="xs"
      className={
        glyph === "agents" ? "issues-side-row agents-overview-entry" : "issues-side-row"
      }
      data-row=""
      isActive={current}
      style={{ "--issues-count-chars": count.length } as CSSProperties}
      aria-current={current ? "page" : undefined}
      aria-label={count ? `${label}, ${countLabel ?? count}` : label}
      icon={<PlaceGlyph name={glyph} />}
      badge={
        count ? (
          <span className="issues-side-count" data-tone={tone} aria-hidden="true">
            {count}
          </span>
        ) : undefined
      }
      trailing={trailing}
      showTrailingOnHover={trailing !== undefined}
      onClick={onClick}
    >
      {label}
    </SidebarMenuItem>
  )
}
