import {
  useContext,
  useRef,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from "react"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { SidebarFrame, openDecisions, pageNames, useSidebarView } from "../../workspace"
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
import { projectGroups, shows, type Computer } from "../model/computers"
import { gatewayStatusLabel, readsFrom } from "../../workspace/model/gateway-id"
import { ComputerSwitch } from "./computer-switch"
import { useComputers } from "./computers"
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
  const every = useEveryCopies()
  const { computers, filter, choose } = useComputers()
  const copies = every.filter(({ gatewayId }) => shows(filter, gatewayId))
  const counts = projectCounts(copies, useProjectOf())
  const groups = projectGroups(channels, computers, filter)
  const sidebar = useSidebarView()
  const { mountedApps } = useContext(InstalledAppsContext)
  const current = sidebar && sidebar.state.view !== "tasks" ? null : placeOf(shown)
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
        {computers.length > 1 ? (
          <ComputerSwitch computers={computers} filter={filter} onChoose={choose} />
        ) : null}
        <ul className="issues-side-nav" aria-label="Places">
          <PlaceRow
            glyph="issues"
            label="Tasks"
            current={isPlace(current, "tasks")}
            count={counts.known ? String(counts.total) : ""}
            onClick={() => {
              sidebar?.dispatch({ type: "workspaceMoved" })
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
          {sidebar ? (
            <PlaceRow
              glyph="library"
              label={pageNames.library}
              current={sidebar.state.view === "library"}
              count=""
              onClick={() => sidebar.dispatch({ type: "showLibrary" })}
            />
          ) : null}
          {sidebar
            ? mountedApps.map((app) => (
                <PlaceRow
                  key={app.appId}
                  glyph="library"
                  label={app.appId}
                  current={
                    sidebar.state.view === "app" && sidebar.state.appId === app.appId
                  }
                  count=""
                  onClick={() => sidebar.dispatch({ type: "showApp", appId: app.appId })}
                />
              ))
            : null}
        </ul>
        {groups.map((group) => (
          <ProjectGroupRows
            key={group.computer?.gatewayId ?? "projects"}
            computer={group.computer}
            heading={group.headed ? "computer" : groups.length === 1 ? "projects" : null}
            channels={group.channels}
            counts={counts.byProject}
            current={current}
          />
        ))}
      </div>
    </SidebarFrame>
  )
}

function ProjectGroupRows({
  computer,
  heading,
  channels,
  counts,
  current,
}: {
  computer: Computer | null
  heading: "computer" | "projects" | null
  channels: readonly { readonly id: string; readonly name: string }[]
  counts: Readonly<Record<string, number>>
  current: Place | null
}): ReactNode {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const headId = `issues-side-projects-${computer?.gatewayId ?? "all"}`
  const status =
    computer && !readsFrom(computer) ? gatewayStatusLabel(computer.status) : null
  const name = heading === "computer" && computer ? computer.label : "Projects"
  const addLabel = heading === "computer" ? `New project on ${name}` : "New project"
  const add = status === null && heading !== null
  return (
    <>
      {heading ? (
        <div className="issues-side-head" data-computer={computer?.kind}>
          <span id={headId}>{name}</span>
          {status ? <span className="issues-side-status">{status}</span> : null}
          {add ? (
            <IconButton
              className="issues-side-add"
              icon="add"
              label={addLabel}
              tone="faint"
              {...tooltip(addLabel)}
              onClick={() => dispatch(openChannelCreation(computer?.gatewayId))}
            />
          ) : null}
        </div>
      ) : null}
      <ul
        className="issues-side-nav"
        data-offline={status !== null || undefined}
        aria-labelledby={heading ? headId : undefined}
        aria-label={heading ? undefined : "Projects"}
      >
        {channels.map((channel) => {
          const open = counts[channel.id]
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
                sidebar?.dispatch({ type: "workspaceMoved" })
                dispatch(showContent({ content: "panes" }))
                dispatch(showProject(channel.id))
              }}
              onDoubleClick={() => {
                sidebar?.dispatch({ type: "workspaceMoved" })
                dispatch(showLead(channel.id))
                requestAnimationFrame(() => focusComposer())
              }}
            />
          )
        })}
      </ul>
    </>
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
