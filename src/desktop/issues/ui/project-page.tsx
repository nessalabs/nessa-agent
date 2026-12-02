import { useCallback, useRef, type KeyboardEvent, type ReactNode } from "react"
import { useDispatch } from "react-redux"
import type { IssueCard } from "@nessa/client"
import { BrowserView, type BrowserLocation } from "../../browser/browser-view"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuShortcut,
} from "../../ui/menu/menu-parts"
import { useCloudBrowserSource } from "../../workspace/ui/chrome/cloud-browser-source"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { boardCards, shownStatus } from "../model/issue-copy"
import { leadTab, type ProjectTab } from "../model/project-tabs"
import { leadOf } from "../adapters/store/project-tabs-root"
import { closeTab, newChatTab, selectTab } from "../adapters/store/project-tabs-commands"
import {
  issuesActions,
  selectProjectCopy,
  selectProjectTabs,
  type IssuesState,
} from "../adapters/store/issues-store"
import { PlaceGlyph, StatusRing } from "./issue-glyphs"
import { useOpenThread } from "./issue-detail"
import { IssuesView, type OpenIssue } from "./issues-view"
import { useFollowProject } from "./issues-context"
import { ThreadAvatar } from "./thread-avatar"
import { ProjectChats } from "./project-chats"
import { AgentTile } from "../../workspace/ui/chrome/agent-tile"
import "./project-page.css"

type WithIssues = { issues: IssuesState }

function useIssuesSelector<T>(select: (state: WithIssues) => T): T {
  return useWorkspaceSelector((state) => select(state as unknown as WithIssues))
}

const openStatuses = new Set(["backlog", "todo", "working", "review"])

export function ProjectPage({ project, panes }: { project: string; panes: ReactNode }) {
  useFollowProject(project)
  const state = useIssuesSelector((root) => selectProjectTabs(root, project))
  const dispatch = useDispatch()
  const front = state.tabs.find((tab) => tab.id === state.front) ?? null
  const openTask: OpenIssue = useCallback(
    (issueId, inTab) =>
      dispatch(
        inTab
          ? issuesActions.taskTabOpened({ project, issueId })
          : issuesActions.taskOpened({ project, issueId }),
      ),
    [dispatch, project],
  )
  const toList = useCallback(
    () => dispatch(issuesActions.backToList({ project })),
    [dispatch, project],
  )
  const openThread = useOpenThread(() => undefined)
  return (
    <div
      className="project-page"
      data-project={project}
      data-front={front?.kind ?? "lead"}
    >
      <TabStrip project={project} tabs={state.tabs} front={state.front} />
      <div
        className="project-tab-body nessa-inset-panel"
        role="tabpanel"
        id={panelId(project)}
        aria-labelledby={tabId(project, state.front)}
      >
        {front === null || front.kind === "chat" ? (
          <div className="project-chat">{panes}</div>
        ) : front.kind === "chats" ? (
          <ProjectChats project={project} peek={front.peek} panes={panes} />
        ) : front.kind === "tasks" ? (
          <IssuesView
            key={`tasks-${project}`}
            project={project}
            page={front.page}
            onOpenPage={openTask}
            onClosePage={toList}
            onOpenThread={openThread}
          />
        ) : front.kind === "task" ? (
          <IssuesView
            key={front.id}
            project={project}
            page={front.issueId}
            onOpenPage={openTask}
            onClosePage={toList}
            onOpenThread={openThread}
          />
        ) : null}
        {state.tabs.map((tab) =>
          tab.kind === "browser" ? (
            <BrowserTab
              key={tab.id}
              project={project}
              tab={tab}
              active={tab.id === state.front}
            />
          ) : null,
        )}
      </div>
    </div>
  )
}

function BrowserTab({
  project,
  tab,
  active,
}: {
  project: string
  tab: Extract<ProjectTab, { kind: "browser" }>
  active: boolean
}) {
  const dispatch = useDispatch()
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const source = useCloudBrowserSource(lead ?? null)
  const moved = useCallback(
    (location: BrowserLocation | null) => {
      if (!location?.url) return
      dispatch(
        issuesActions.browserMoved({
          project,
          tab: tab.id,
          url: location.url,
          title: hostOf(location.url),
        }),
      )
    },
    [dispatch, project, tab.id],
  )
  return (
    <BrowserView
      className="project-browser"
      active={active}
      forwardSource={source}
      initialUrl={tab.url}
      onLocationChange={moved}
      aria-label={tab.title ?? "Browser"}
    />
  )
}

function tabId(project: string, tab: string): string {
  return `project-tab-${project}-${tab}`
}

function panelId(project: string): string {
  return `project-panel-${project}`
}

function hostOf(url: string): string | null {
  if (!URL.canParse(url)) return null
  const at = new URL(url)
  return at.host || null
}

function TabStrip({
  project,
  tabs,
  front,
}: {
  project: string
  tabs: readonly ProjectTab[]
  front: string
}) {
  const dispatch = useWorkspaceDispatch()
  const name = useWorkspaceSelector(
    (root) => root.workspace.channels.find((each) => each.id === project)?.name ?? "",
  )
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const leadWorking = useWorkspaceSelector((root) =>
    lead && Object.hasOwn(root.workspace.sessions, lead)
      ? root.workspace.sessions[lead]?.status === "running"
      : false,
  )
  const copy = useIssuesSelector((root) => selectProjectCopy(root, project))
  const open = boardCards(copy).filter((card) =>
    openStatuses.has(shownStatus(copy, card)),
  ).length
  const choose = (tab: string) => dispatch(selectTab(project, tab))
  const list = useRef<HTMLDivElement>(null)
  const shut = (tab: string) => {
    const held = list.current?.contains(document.activeElement) ?? false
    dispatch(closeTab(project, tab))
    if (held)
      requestAnimationFrame(() =>
        list.current
          ?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
          ?.focus(),
      )
  }
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const ids = [leadTab, ...tabs.map((tab) => tab.id)]
    const at = ids.indexOf(front)
    const next =
      event.key === "ArrowRight"
        ? ids[(at + 1) % ids.length]
        : event.key === "ArrowLeft"
          ? ids[(at + ids.length - 1) % ids.length]
          : event.key === "Home"
            ? ids[0]
            : event.key === "End"
              ? ids[ids.length - 1]
              : undefined
    if (next === undefined) return
    event.preventDefault()
    const list = event.currentTarget
    choose(next)
    requestAnimationFrame(() =>
      list.querySelector<HTMLElement>(`[data-tab="${CSS.escape(next)}"]`)?.focus(),
    )
  }
  return (
    <div className="project-tabs">
      <div
        ref={list}
        className="project-tabs-list"
        role="tablist"
        aria-label={name}
        onKeyDown={onKeyDown}
      >
        <TabButton
          project={project}
          id={leadTab}
          selected={front === leadTab}
          label={`${name} lead`}
          icon={
            <ThreadAvatar
              className="project-tab-avatar"
              sessionId={lead ?? project}
              name={`${name} lead`}
              working={leadWorking}
            />
          }
          onSelect={choose}
        />
        {tabs.map((tab) => (
          <ProjectTabButton
            key={tab.id}
            project={project}
            tab={tab}
            selected={tab.id === front}
            onSelect={choose}
            onClose={shut}
          />
        ))}
      </div>
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="project-tabs-add"
            aria-label="Open a tab"
            title="Open a tab"
          >
            <DesktopIcon name="add" />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="start" sideOffset={4} className="project-tabs-menu">
          <MenuItem onSelect={() => dispatch(issuesActions.tasksAdded({ project }))}>
            <PlaceGlyph name="issues" />
            Tasks
            <MenuShortcut>{open} open</MenuShortcut>
          </MenuItem>
          <MenuItem onSelect={() => dispatch(issuesActions.chatsAdded({ project }))}>
            <DesktopIcon name="search" />
            Chats
          </MenuItem>
          <MenuItem onSelect={() => dispatch(newChatTab(project))}>
            <DesktopIcon name="newSession" />
            New chat
          </MenuItem>
          <MenuItem
            onSelect={() => dispatch(issuesActions.browserAdded({ project, url: "" }))}
          >
            <DesktopIcon name="site" />
            Browser
          </MenuItem>
        </DropdownMenuContent>
      </DropdownMenu>
      <span className="project-tabs-space" data-tauri-drag-region />
    </div>
  )
}

function ProjectTabButton({
  project,
  tab,
  selected,
  onSelect,
  onClose,
}: {
  project: string
  tab: ProjectTab
  selected: boolean
  onSelect: (id: string) => void
  onClose: (id: string) => void
}) {
  const label = useTabLabel(project, tab)
  return (
    <TabButton
      project={project}
      id={tab.id}
      selected={selected}
      label={label.text}
      icon={label.icon}
      onSelect={onSelect}
      onClose={onClose}
    />
  )
}

function useTabLabel(
  project: string,
  tab: ProjectTab,
): { text: string; icon: ReactNode } {
  const copy = useIssuesSelector((root) => selectProjectCopy(root, project))
  const session = useWorkspaceSelector((root) =>
    tab.kind === "chat" && Object.hasOwn(root.workspace.sessions, tab.sessionId)
      ? root.workspace.sessions[tab.sessionId]
      : undefined,
  )
  if (tab.kind === "tasks") return { text: "Tasks", icon: <PlaceGlyph name="issues" /> }
  if (tab.kind === "chats") return { text: "Chats", icon: <DesktopIcon name="search" /> }
  if (tab.kind === "task") {
    const card: IssueCard | undefined = Object.hasOwn(copy.held, tab.issueId)
      ? copy.held[tab.issueId]
      : undefined
    return {
      text: card ? card.title : "Task",
      icon: <StatusRing status={card ? shownStatus(copy, card) : "todo"} />,
    }
  }
  if (tab.kind === "chat") {
    const text = session?.title.trim() ? session.title : "New chat"
    return {
      text,
      icon: session ? (
        <AgentTile model={session.model} size={18} />
      ) : (
        <DesktopIcon name="newSession" />
      ),
    }
  }
  return {
    text: tab.title ?? (tab.url ? (hostOf(tab.url) ?? tab.url) : "New tab"),
    icon: <DesktopIcon name="site" />,
  }
}

function TabButton({
  project,
  id,
  selected,
  label,
  icon,
  onSelect,
  onClose,
}: {
  project: string
  id: string
  selected: boolean
  label: string
  icon: ReactNode
  onSelect: (id: string) => void
  onClose?: (id: string) => void
}) {
  return (
    <div
      role="tab"
      id={tabId(project, id)}
      tabIndex={selected ? 0 : -1}
      aria-selected={selected}
      aria-controls={selected ? panelId(project) : undefined}
      aria-keyshortcuts={onClose ? "Delete" : undefined}
      className="project-tab"
      data-tab={id}
      title={label}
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
        }
      }}
    >
      <span className="project-tab-icon">{icon}</span>
      <span className="project-tab-label">{label}</span>
      {onClose ? (
        <button
          type="button"
          className="project-tab-close"
          aria-label={`Close ${label}`}
          tabIndex={-1}
          onClick={(event) => {
            event.stopPropagation()
            onClose(id)
          }}
        >
          <DesktopIcon name="close" size={11} />
        </button>
      ) : null}
    </div>
  )
}
