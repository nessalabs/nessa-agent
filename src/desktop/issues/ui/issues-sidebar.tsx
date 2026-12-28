import { composerFieldSelector } from "../../model/composer-field"
import { AppFace, projectFace } from "../../ui/app-face/app-face"
import {
  useContext,
  useMemo,
  useRef,
  useState,
  type ComponentPropsWithRef,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from "react"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { SidebarFrame, openDecisions, pageNames, useSidebarView } from "../../workspace"
import { openChannelCreation, showContent } from "../../workspace/adapters/store/commands"
import { IconButton } from "../../ui/icon-button"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { tooltip } from "../../ui/tooltip"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { selectWaitingDecisionCount } from "../../workspace/adapters/store/selectors"
import { useOwnProjects } from "./own-projects"
import { useRowFocusKept } from "../../workspace/ui/row-focus"
import { ChannelSettingsButton } from "../../workspace/ui/channel-settings/channel-settings"
import { projectCounts } from "../model/every-project"
import {
  issuesActions,
  selectIssuesShown,
  selectProjectTabs,
  type IssuesShown,
  type IssuesState,
} from "../adapters/store/issues-store"
import { selectHeldApps } from "../adapters/store/places-slice"
import { listedApps } from "../model/app-places"
import { appSpaceOf, homeOf } from "../model/space"
import { useIssuesSelector } from "./issues-selector"
import { showLead, showProject } from "../adapters/store/project-tabs-commands"
import { PlaceGlyph, type PlaceGlyphName } from "./issue-glyphs"
import { EveryProjectFeeds, useEveryCopies, useProjectOf } from "./every-project"
import { projectGroups, shows, type Computer } from "../model/computers"
import { gatewayStatusLabel, readsFrom } from "../../workspace/model/gateway-id"
import { ComputerSwitch } from "./computer-switch"
import { useComputers } from "./computers"
import { librarySpace } from "../model/space"
import { leadTab } from "../model/project-tabs"
import { PlayingSign, usePlacesPlaying } from "./kept-pages"
import { GeneralTabs, SectionFold, useGeneralShown } from "./general-tabs"
import { ProjectContextMenu } from "./project-menu"
import { usePinnedProjects } from "./pinned-projects"
import { sidebarProjects } from "../model/pinned-projects"
import "./issues-sidebar.css"
import { appName } from "../../installed-apps/model/app-name"
import { sidebarView } from "../../installed-apps/model/app-views"
import { OpenAppBeside } from "../../installed-apps/ui/open-app-beside"

type Place = "tasks" | "projects" | { project: string }

function placeOf(shown: IssuesShown): Place | null {
  if (shown.kind === "all" || shown.kind === "page") return "tasks"
  if (shown.kind === "projects") return "projects"
  if (shown.kind === "project") return { project: shown.project }
  return null
}

function isPlace(current: Place | null, place: Place): boolean {
  if (current === null) return false
  if (typeof place === "string") return current === place
  return typeof current !== "string" && current.project === place.project
}

function focusComposer(frames = 12) {
  const field = document.querySelector<HTMLElement>(
    `.project-chat [data-pane-focused] .desktop-composer ${composerFieldSelector}`,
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
  const channels = useOwnProjects()
  const needs = useWorkspaceSelector(selectWaitingDecisionCount)
  const every = useEveryCopies()
  const { computers, filter, choose } = useComputers()
  const copies = every.filter(({ gatewayId }) => shows(filter, gatewayId))
  const counts = projectCounts(copies, useProjectOf())
  const ids = useMemo(() => channels.map((channel) => channel.id), [channels])
  const { pins, pinnedNow, toggle } = usePinnedProjects(ids)
  const shownProject = shown.kind === "project" ? shown.project : null
  const groups = projectGroups(
    sidebarProjects(pins, channels, shownProject),
    computers,
    filter,
  )
  const sidebar = useSidebarView()
  const { listing } = useContext(InstalledAppsContext)
  const held = useIssuesSelector(selectHeldApps)
  const apps = listing.kind === "ready" ? listedApps(listing.apps, held) : []
  const current = sidebar && sidebar.state.view !== "tasks" ? null : placeOf(shown)
  const libraryFront = useWorkspaceSelector(
    (root) =>
      selectProjectTabs(root as unknown as { issues: IssuesState }, librarySpace).front,
  )
  const general = useGeneralShown() && current !== null
  const playing = usePlacesPlaying()
  const tree = useRef<HTMLDivElement>(null)
  useRowFocusKept(tree, "[data-row]")
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const rows = [
      ...(tree.current?.querySelectorAll<HTMLElement>("[data-row]") ?? []),
    ].filter((row) => !row.closest("[hidden]"))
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
            count={counts.known && counts.total > 0 ? String(counts.total) : ""}
            onClick={() => {
              sidebar?.dispatch({ type: "workspaceMoved" })
              dispatch(showContent({ content: "panes" }))
              dispatch(issuesActions.allShown())
            }}
          />
          {needs > 0 ? (
            <PlaceRow
              glyph="needsYou"
              label="Decisions"
              current={false}
              count={String(needs)}
              countLabel={`${needs} ${needs === 1 ? "waits" : "wait"} on you`}
              tone="ask"
              onClick={() => openDecisions()}
            />
          ) : null}
          <PlaceRow
            glyph="project"
            label="Projects"
            current={isPlace(current, "projects")}
            count=""
            onClick={() => {
              sidebar?.dispatch({ type: "workspaceMoved" })
              dispatch(showContent({ content: "panes" }))
              dispatch(issuesActions.projectsListShown())
            }}
          />
          {sidebar ? (
            <PlaceRow
              glyph="library"
              label={pageNames.library}
              current={
                isPlace(current, { project: librarySpace }) && libraryFront === leadTab
              }
              count=""
              onClick={() => sidebar.dispatch({ type: "showLibrary" })}
            />
          ) : null}
          {sidebar
            ? apps.map((app) => (
                <PlaceRow
                  key={app.pluginId}
                  glyph="app"
                  icon={
                    <span className="issues-side-slot">
                      <AppFace
                        face={{ kind: "app", name: appName(app.pluginId) }}
                        size={16}
                      />
                    </span>
                  }
                  label={appName(app.pluginId)}
                  current={isPlace(current, { project: appSpaceOf(app.pluginId) })}
                  playing={playing.has(appSpaceOf(app.pluginId))}
                  count=""
                  trailing={
                    shown.kind === "project" &&
                    app.mountedSidebar === true &&
                    homeOf(shown.project) !== "app" &&
                    sidebarView(app)?.places.includes("pane") ? (
                      <OpenAppBeside appId={app.pluginId} />
                    ) : undefined
                  }
                  onClick={() => {
                    sidebar.dispatch({ type: "workspaceMoved" })
                    dispatch(showContent({ content: "panes" }))
                    dispatch(showProject(appSpaceOf(app.pluginId)))
                  }}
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
            current={current}
            pinnedNow={pinnedNow}
            onPin={toggle}
          />
        ))}
        <GeneralTabs active={general} />
      </div>
    </SidebarFrame>
  )
}

function ProjectGroupRows({
  computer,
  heading,
  channels,
  current,
  pinnedNow,
  onPin,
}: {
  computer: Computer | null
  heading: "computer" | "projects" | null
  channels: readonly { readonly id: string; readonly name: string }[]
  current: Place | null
  pinnedNow: (project: string) => boolean
  onPin: (project: string) => void
}): ReactNode {
  const dispatch = useWorkspaceDispatch()
  const sidebar = useSidebarView()
  const headId = `issues-side-projects-${computer?.gatewayId ?? "all"}`
  const status =
    computer && !readsFrom(computer) ? gatewayStatusLabel(computer.status) : null
  const name = heading === "computer" && computer ? computer.label : "Projects"
  const addLabel = heading === "computer" ? `New project on ${name}` : "New project"
  const add = status === null && heading !== null
  const playing = usePlacesPlaying()
  const [expanded, setExpanded] = useState(false)
  const [folded, setFolded] = useState(false)
  const folds = channels.length > shortList + 1
  const shownChannels =
    folds && !expanded
      ? channels.filter(
          (channel, index) =>
            index < shortList || isPlace(current, { project: channel.id }),
        )
      : channels
  const hidden = channels.length - shownChannels.length
  return (
    <>
      {heading ? (
        <div className="issues-side-head" data-computer={computer?.kind} data-plain="">
          <span>
            <SectionFold
              id={headId}
              label={name}
              open={!folded}
              onToggle={() => setFolded((was) => !was)}
            />
          </span>
          {status ? <span className="issues-side-status">{status}</span> : null}
          {add ? (
            <IconButton
              className="issues-side-add"
              icon="add"
              size="tab"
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
        hidden={folded}
        aria-labelledby={heading ? headId : undefined}
        aria-label={heading ? undefined : "Projects"}
      >
        {shownChannels.map((channel) => {
          const open = () => {
            sidebar?.dispatch({ type: "workspaceMoved" })
            dispatch(showContent({ content: "panes" }))
            dispatch(showProject(channel.id))
          }
          return (
            <ProjectContextMenu
              key={channel.id}
              id={channel.id}
              pinned={pinnedNow(channel.id)}
              onOpen={open}
              onPin={() => onPin(channel.id)}
            >
              <PlaceRow
                glyph="project"
                icon={
                  <span className="issues-side-slot">
                    <AppFace face={projectFace(channel.id, channel.name)} size={16} />
                  </span>
                }
                label={channel.name}
                current={isPlace(current, { project: channel.id })}
                playing={playing.has(channel.id)}
                count=""
                trailing={
                  <ChannelSettingsButton
                    channelId={channel.id}
                    name={channel.name}
                    size="tab"
                  />
                }
                onClick={open}
                onDoubleClick={() => {
                  sidebar?.dispatch({ type: "workspaceMoved" })
                  dispatch(showLead(channel.id))
                  requestAnimationFrame(() => focusComposer())
                }}
              />
            </ProjectContextMenu>
          )
        })}
        {folds ? (
          <SidebarMenuItem
            size="xs"
            className="issues-side-row issues-side-more"
            data-row=""
            aria-expanded={expanded}
            icon={
              <span className="issues-side-slot">
                <DesktopIcon name={expanded ? "chevronUp" : "chevronDown"} />
              </span>
            }
            onClick={() => setExpanded((was) => !was)}
          >
            {expanded ? "Show less" : `${hidden} more`}
          </SidebarMenuItem>
        ) : null}
      </ul>
    </>
  )
}

const shortList = 4

function PlaceRow({
  glyph,
  icon,
  label,
  current,
  count,
  countLabel,
  tone,
  playing = false,
  trailing,
  onClick,
  onDoubleClick,
  ...rest
}: Omit<ComponentPropsWithRef<"button">, "onClick" | "onDoubleClick"> & {
  glyph: PlaceGlyphName
  icon?: ReactNode
  label: string
  current: boolean
  count: string
  countLabel?: string
  tone?: "ask"
  playing?: boolean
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
      style={{ "--issues-count-chars": playing ? 2.5 : count.length } as CSSProperties}
      aria-current={current ? "page" : undefined}
      aria-label={
        count
          ? `${label}, ${countLabel ?? count}`
          : playing
            ? `${label}, playing sound`
            : label
      }
      icon={
        icon ?? (
          <span className="issues-side-slot">
            <PlaceGlyph name={glyph} />
          </span>
        )
      }
      badge={
        count ? (
          <span
            className="issues-side-count nessa-count"
            data-tone={tone}
            aria-hidden="true"
          >
            {count}
          </span>
        ) : playing ? (
          <span className="issues-side-count">
            <PlayingSign />
          </span>
        ) : undefined
      }
      trailing={trailing}
      showTrailingOnHover={trailing !== undefined}
      {...rest}
      onClick={onClick}
      onDoubleClick={onDoubleClick}
    >
      {label}
    </SidebarMenuItem>
  )
}
