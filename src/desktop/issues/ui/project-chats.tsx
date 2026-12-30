import { memo, useMemo, useState, type KeyboardEvent, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { EmptyArt } from "@nessa-ui/react/empty-art"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { FocusView } from "@nessa-ui/react/focus-view"
import { GroupHeader } from "@nessa-ui/react/group-header"
import { SearchField } from "@nessa-ui/react/search-field"
import { useNow } from "../../../clock"
import { chatCard } from "../../chat-card/model/chat-card-mark"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { ListRow } from "../../ui/list-row"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuLabel,
  MenuRadioGroup,
  MenuRadioItem,
} from "../../ui/menu/menu-parts"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { selectSession } from "../../workspace/adapters/store/selectors"
import {
  isDefaultChannel,
  modelsWhere,
} from "../../workspace/application/workspace-state"
import { sessionTime } from "../../workspace/model/time-labels"
import type { SessionSummary } from "../../workspace/model/workspace-index"
import { ChatSign } from "../../workspace/ui/chrome/chat-sign"
import { AgentTile } from "../../workspace/ui/chrome/agent-tile"
import {
  chatsGroups,
  chatsSorts,
  statusWords,
  type ChatsSort,
} from "../model/project-chats"
import { leadOf } from "../adapters/store/project-tabs-root"
import { newChatTab, peekChat, pickChat } from "../adapters/store/project-tabs-commands"
import { issuesActions, selectChatsSort } from "../adapters/store/issues-store"
import { inNewTab } from "./open-issue"
import { useStartChat } from "./use-start-chat"
import { isGeneral } from "../model/general-tabs"
import { ListScroll } from "./list-scroll"
import "./project-chats.css"

import { type WithIssues, useIssuesSelector } from "./issues-selector"
import { projectOfPlace, spaceOf } from "../model/space"
import { selectAppProjects } from "../adapters/store/places-slice"

function typing(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable || target.matches("input, textarea, select"))
  )
}

const down: ReadonlySet<string> = new Set(["j", "ArrowDown"])
const up: ReadonlySet<string> = new Set(["k", "ArrowUp"])

export function ProjectChats({
  project: place,
  peek,
  panes,
}: {
  project: string
  peek: string | null
  panes: ReactNode
}) {
  const dispatch = useWorkspaceDispatch()
  const startChat = useStartChat()
  const project = useIssuesSelector(
    (root) => projectOfPlace(place, selectAppProjects(root)) ?? place,
  )
  const sessions = useWorkspaceSelector((root) => root.workspace.sessions)
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const sort = useWorkspaceSelector((root) =>
    selectChatsSort(root as unknown as WithIssues, project),
  )
  const general = isGeneral(project)
  const all = useMemo(() => {
    const list = Object.values(sessions)
    if (!general) return list
    return list
      .filter((session) => isDefaultChannel(session.channelId))
      .map((session) => ({ ...session, channelId: project }))
  }, [sessions, general, project])
  const [surface, setSurface] = useState<HTMLElement | null>(null)
  return (
    <ChatsList
      project={project}
      sessions={all}
      lead={lead}
      sort={sort}
      onSort={(next) => dispatch(issuesActions.chatsSorted({ project, sort: next }))}
      onPick={(sessionId, inTab) =>
        inTab
          ? dispatch(pickChat(project, sessionId, true))
          : dispatch(peekChat(project, sessionId))
      }
      onOpen={(sessionId) => dispatch(pickChat(project, sessionId, false))}
      onPeek={(sessionId) => dispatch(peekChat(project, sessionId))}
      onNew={() => startChat(newChatTab(place))}
      onSurface={setSurface}
      kept={
        spaceOf(place).kind === "app" ? undefined : "This project’s chats are kept here."
      }
    >
      {(order) =>
        peek !== null && surface !== null ? (
          <ChatPeek
            project={project}
            sessionId={peek}
            order={order}
            panes={panes}
            surface={surface}
          />
        ) : null
      }
    </ChatsList>
  )
}

export function ChatsList({
  project,
  sessions,
  lead,
  sort,
  onSort,
  onPick,
  onOpen,
  onPeek,
  onNew,
  onSurface,
  notice,
  kept,
  children,
}: {
  project: string
  sessions: readonly SessionSummary[]
  lead: string | undefined
  sort: ChatsSort
  onSort: (sort: ChatsSort) => void
  onPick: (sessionId: string, inTab: boolean) => void
  onOpen: (sessionId: string) => void
  onPeek?: (sessionId: string) => void
  onNew?: () => void
  onSurface?: (surface: HTMLElement | null) => void
  notice?: ReactNode
  kept?: string
  children?: (order: readonly string[]) => ReactNode
}) {
  const [query, setQuery] = useState("")
  const models = useWorkspaceSelector((state) => modelsWhere(state.workspace, project))
  const groups = useMemo(
    () => chatsGroups(sessions, { project, lead, query, sort, models }),
    [sessions, project, lead, query, sort, models],
  )
  const order = useMemo(
    () => groups.flatMap((group) => group.sessions.map((session) => session.id)),
    [groups],
  )
  const onListKey = (event: KeyboardEvent<HTMLDivElement>) => {
    if (typing(event.target) || event.metaKey || event.ctrlKey || event.altKey) return
    const row = (event.target as HTMLElement).closest<HTMLElement>("[data-chat]")
    const at = row ? order.indexOf(row.dataset.chat ?? "") : -1
    let next: string | undefined
    if (down.has(event.key)) next = order[Math.min(order.length - 1, at + 1)]
    else if (up.has(event.key)) next = order[Math.max(0, at - 1)]
    else if (event.key === " " && row?.dataset.chat && onPeek) {
      event.preventDefault()
      onPeek(row.dataset.chat)
      return
    } else if (event.key === "Enter" && row?.dataset.chat) {
      event.preventDefault()
      onOpen(row.dataset.chat)
      return
    } else return
    event.preventDefault()
    if (next === undefined) return
    event.currentTarget
      .querySelector<HTMLElement>(`[data-chat="${CSS.escape(next)}"]`)
      ?.focus()
  }
  return (
    <div
      className="project-chats"
      data-project={project}
      onKeyDown={onListKey}
      ref={
        onSurface
          ? (node) => onSurface(node?.closest<HTMLElement>(".project-tab-body") ?? null)
          : undefined
      }
    >
      <div className="project-chats-head">
        <h1 className="project-chats-title">Chats</h1>
        <SearchField
          className="project-chats-search"
          aria-label="Search chats"
          placeholder="Search"
          value={query}
          onValueChange={setQuery}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              setQuery("")
              event.currentTarget.blur()
            }
          }}
        />
        <SortMenu sort={sort} onSort={onSort} />
        {onNew && (groups.length > 0 || query.trim()) ? (
          <Button
            variant="inverse"
            size="30"
            className="project-chats-new"
            onClick={onNew}
          >
            <DesktopIcon name="add" />
            New chat
          </Button>
        ) : null}
      </div>
      <ListScroll query={query}>
        {notice ? <div className="project-chats-notice">{notice}</div> : null}
        {groups.length === 0 && notice ? null : groups.length === 0 ? (
          <EmptyState
            className="project-chats-empty"
            media={query.trim() ? undefined : <EmptyArt scene="chats" />}
            title={query.trim() ? `No chats match “${query.trim()}”` : "No chats yet"}
            description={
              query.trim()
                ? undefined
                : isGeneral(project)
                  ? "Chats outside a project are kept here."
                  : kept
            }
            action={
              onNew && !query.trim() ? (
                <Button variant="inverse" size="30" onClick={onNew}>
                  New chat
                </Button>
              ) : undefined
            }
          />
        ) : (
          groups.map((group) => (
            <section
              key={group.id}
              className="project-chats-group"
              data-group={group.id}
              aria-label={group.label}
            >
              <GroupHeader
                label={group.label}
                count={group.id === "coordinator" ? undefined : group.sessions.length}
              />
              <ul className="project-chats-rows">
                {group.sessions.map((session) => (
                  <ChatRow key={session.id} sessionId={session.id} onPick={onPick} />
                ))}
              </ul>
            </section>
          ))
        )}
      </ListScroll>
      {children?.(order)}
    </div>
  )
}

function ChatPeek({
  project,
  sessionId,
  order,
  panes,
  surface,
}: {
  project: string
  sessionId: string
  order: readonly string[]
  panes: ReactNode
  surface: HTMLElement
}) {
  const dispatch = useWorkspaceDispatch()
  const session = useWorkspaceSelector((root) => selectSession(root, sessionId))
  const title = session?.title.trim() ? session.title : "New chat"
  const step = (by: number) => {
    const next = order[order.indexOf(sessionId) + by]
    if (next !== undefined) dispatch(peekChat(project, next))
  }
  const open = () => dispatch(pickChat(project, sessionId, false))
  return (
    <FocusView
      open
      container={surface}
      onOpenChange={(next) => {
        if (!next) dispatch(peekChat(project, null))
      }}
      title={title}
      className="project-peek"
      data-peek={sessionId}
      onKeyDown={(event) => {
        if (!event.currentTarget.contains(event.target as Node)) return
        if (event.key === "Enter" && (event.metaKey || event.ctrlKey)) {
          event.preventDefault()
          open()
          return
        }
        if (typing(event.target) || event.metaKey || event.ctrlKey || event.altKey) return
        if (down.has(event.key)) step(1)
        else if (up.has(event.key)) step(-1)
        else if (event.key === " ") dispatch(peekChat(project, null))
        else return
        event.preventDefault()
      }}
      toolbar={
        <div className="project-peek-head">
          {session ? <AgentTile model={session.model} size={28} /> : null}
          <div className="project-peek-words">
            <span className="project-peek-title">{title}</span>
            <PeekStatus sessionId={sessionId} />
          </div>
          <button
            type="button"
            className="project-peek-open"
            aria-label="Open as a tab"
            title="Open as a tab"
            onClick={open}
          >
            <DesktopIcon name="maximize" />
          </button>
        </div>
      }
    >
      <div className="project-chat project-peek-chat">{panes}</div>
    </FocusView>
  )
}

function PeekStatus({ sessionId }: { sessionId: string }) {
  const session = useWorkspaceSelector((root) => selectSession(root, sessionId))
  const now = useNow(30_000)
  if (!session) return null
  return (
    <span className="project-peek-status" data-status={session.status}>
      {session.status === "idle"
        ? sessionTime(session.updatedAt, now)
        : statusWords[session.status]}
    </span>
  )
}

function SortMenu({
  sort,
  onSort,
}: {
  sort: ChatsSort
  onSort: (sort: ChatsSort) => void
}) {
  const label = chatsSorts.find((each) => each.id === sort)?.label ?? ""
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="project-chats-sort"
          aria-label={`Sort chats: ${label}`}
          title={`Sort: ${label}`}
        >
          <DesktopIcon name="sort" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" sideOffset={6} className="project-chats-sort-menu">
        <MenuLabel>Sort chats by</MenuLabel>
        <MenuRadioGroup
          value={sort}
          onValueChange={(value) => onSort(value as ChatsSort)}
        >
          {chatsSorts.map((each) => (
            <MenuRadioItem key={each.id} value={each.id}>
              {each.label}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

const ChatRow = memo(function ChatRow({
  sessionId,
  onPick,
}: {
  sessionId: string
  onPick: (sessionId: string, inTab: boolean) => void
}) {
  const session = useWorkspaceSelector((root) => selectSession(root, sessionId))
  const now = useNow(30_000)
  if (!session) return null
  const title = session.title.trim() ? session.title : "New chat"
  return (
    <li className="project-chats-item">
      <ListRow
        as="button"
        className="project-chats-row"
        data-chat={sessionId}
        {...chatCard(sessionId, "pointer")}
        data-status={session.status}
        leading={<AgentTile model={session.model} size={20} />}
        title={title}
        description={session.preview || undefined}
        trailing={
          <span className="project-chats-time">
            <ChatSign sessionId={sessionId} />
            {session.status === "running"
              ? "now"
              : session.updatedAt > 0
                ? sessionTime(session.updatedAt, now)
                : null}
          </span>
        }
        onClick={(event) => onPick(sessionId, inNewTab(event))}
        onAuxClick={(event) => {
          if (event.button === 1) onPick(sessionId, true)
        }}
      />
    </li>
  )
})
