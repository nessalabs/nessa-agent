import {
  memo,
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent as ReactKeyboardEvent,
} from "react"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { GroupHeader } from "@nessa-ui/react/group-header"
import { SearchField } from "@nessa-ui/react/search-field"
import { VirtualStack } from "@nessa-ui/react/virtual-stack"
import { chatCard } from "../../../chat-card/model/chat-card-mark"
import { useRunningFirstPreference } from "../../../adapters/window-preferences"
import { DesktopIcon } from "../../../ui/icons"
import {
  archiveSession,
  newSession,
  openChannel,
  searchList,
  openSession,
} from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import {
  listPaintFrame,
  usePaintedWithPanes,
} from "../../adapters/store/paint-with-panes"
import {
  sameListGroups,
  selectChannel,
  selectChannelShells,
  selectFocusedSessionId,
  selectListGroups,
  selectSession,
  selectSessionListOpen,
  selectShownSessionIds,
  selectView,
} from "../../adapters/store/selectors"
import { contextMenuFromKey } from "../../adapters/dom/context-menu-key"
import { useNow } from "../../../../clock"
import { sessionTime } from "../../model/time-labels"
import { sameWords } from "../../model/transcript"
import { paneItemKey, sessionItem } from "../../model/pane-item"
import { AgentTile } from "../chrome/agent-tile"
import { ChatSign } from "../chrome/chat-sign"
import { StatusGlyph } from "../chrome/status-glyph"
import { ColumnHeader } from "../../../ui/column-header"
import { IconButton } from "../../../ui/icon-button"
import { ListRow } from "../../../ui/list-row"
import { SessionMenuItems, useBesideKey, useOpenFromRow } from "../session-actions"
import { useWorkspaceFrame } from "../workspace-frame"
import "./session-list.css"
import { TerminalRows } from "../terminals/terminal-rows"
import "../../../ui/pill-ink.css"
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuTrigger,
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
} from "../../../ui/menu"
import { knownToSource } from "../../model/revision"
import { useRowFocusKept } from "../row-focus"
import { useSessionRowActions, type SessionRowActions } from "../session-row-actions"

const identity = (id: string) => id
const alwaysHoldEnd = () => true

export const SessionList = memo(function SessionList() {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const frame = useWorkspaceFrame()
  const open = useWorkspaceSelector(selectSessionListOpen)
  const view = useWorkspaceSelector(selectView)
  const channel = useWorkspaceSelector((state) => selectChannel(state, view.channelId))
  const query = view.query ?? ""
  const setQuery = (next: string) => dispatch(searchList({ query: next }))
  const [runningFirst] = useRunningFirstPreference()
  const groups = useWorkspaceSelector(
    (state) => selectListGroups(state, query, runningFirst === "on"),
    sameListGroups,
  )
  const hasTerminals = useWorkspaceSelector(
    (state) => !query && selectChannelShells(state, view.channelId).length > 0,
  )
  const listRef = useRef<HTMLDivElement>(null)
  const pendingFocus = useRef<{ readonly attr: string; readonly id: string } | null>(null)
  useRowFocusKept(listRef, "[data-session-row], [data-coordinator-start]")
  const title = channel?.name ?? ""
  const { start, walked } = useMemo(() => {
    const ordered = groups.flatMap((group) => group.ids)
    const coordinator = groups.find((group) => group.start !== undefined)?.start
    return {
      start: coordinator,
      walked: coordinator === undefined ? ordered : [coordinator, ...ordered],
    }
  }, [groups])
  const focusedId = usePaintedWithPanes(selectFocusedSessionId, listPaintFrame)
  const tabStop = focusedId && walked.includes(focusedId) ? focusedId : walked[0]
  const keptByGroup = useMemo(() => {
    const map = new Map<string, readonly string[]>()
    if (!tabStop) return map
    for (const group of groups) {
      if (group.ids.includes(tabStop)) map.set(group.id, [tabStop])
    }
    return map
  }, [groups, tabStop])

  useEffect(() => {
    const wanted = pendingFocus.current
    if (!wanted) return
    if (!walked.includes(wanted.id)) {
      pendingFocus.current = null
      return
    }
    const target = listRef.current?.querySelector<HTMLElement>(
      `[${wanted.attr}="${CSS.escape(wanted.id)}"]`,
    )
    if (!target) return
    pendingFocus.current = null
    target.scrollIntoView?.({ block: "nearest" })
    target.focus()
  }, [tabStop, groups, walked])

  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    if (!event.currentTarget.contains(event.target as Node)) return
    if (event.defaultPrevented) return
    if (
      !(event.target instanceof Element) ||
      !event.target.closest("[data-session-row], [data-coordinator-start]")
    )
      return
    if (contextMenuFromKey(event)) return
    const walk: Record<string, (at: number) => number> = {
      ArrowDown: (at) => at + 1,
      ArrowUp: (at) => at - 1,
      Home: () => 0,
      End: () => walked.length - 1,
    }
    if (!Object.hasOwn(walk, event.key)) return
    event.preventDefault()
    const focused = selectFocusedSessionId(store.getState())
    const at = walked.findIndex((id) => id === focused)
    const next = walked[Math.min(Math.max(walk[event.key](at), 0), walked.length - 1)]
    if (!next) return
    const row = next === start ? "data-coordinator-start" : "data-session-row"
    if (next !== start) dispatch(openSession({ sessionId: next }))
    else if (view.channelId !== undefined)
      dispatch(openChannel({ channelId: view.channelId }))
    const target = listRef.current?.querySelector<HTMLElement>(
      `[${row}="${CSS.escape(next)}"]`,
    )
    if (target) {
      pendingFocus.current = null
      target.focus()
    } else {
      pendingFocus.current = { attr: row, id: next }
    }
  }

  const shortcut = frame.shortcut("search")
  return (
    <section
      className="workspace-list"
      data-flip="region"
      data-flip-id="list-column"
      aria-label={title}
      inert={!open}
      aria-hidden={!open || undefined}
    >
      <div className="workspace-list-inner" data-flip="slide" data-flip-id="list">
        <ColumnHeader
          title={title}
          flipId="column-title"
          icon={<DesktopIcon name={channel?.private ? "privateChannel" : "channel"} />}
          action={
            <IconButton
              icon="newSession"
              label="New chat"
              shortcut={frame.shortcut("newSession")}
              onClick={() => dispatch(newSession())}
            />
          }
        >
          <SearchField
            className="workspace-search"
            size="md"
            aria-label="Search chats"
            placeholder="Search chats"
            value={query}
            onValueChange={setQuery}
            icon={<DesktopIcon name="search" />}
            shortcut={shortcut}
            onKeyDown={(event) => {
              if (event.key !== "Escape" || !query) return
              event.preventDefault()
              setQuery("")
            }}
          />
        </ColumnHeader>
        <div
          className="workspace-list-scroll"
          ref={listRef}
          role="group"
          aria-label="Sessions"
          onKeyDown={onKeyDown}
        >
          {walked.length === 0 && !hasTerminals ? (
            <EmptyState
              className="workspace-list-empty desktop-pill-ink"
              variant="compact"
              title={query ? "No chats match" : "No chats yet"}
            />
          ) : null}
          {groups.map((group, index) => {
            const summarized = group.id === "needs-you" || group.id === "coordinator"
            const kept = keptByGroup.get(group.id)
            return (
              <div
                key={group.id}
                role="listbox"
                data-list-group={group.id}
                aria-label={
                  group.start === undefined
                    ? `${group.label} ${group.ids.length}`
                    : group.label
                }
              >
                <GroupHeader
                  aria-hidden="true"
                  className="workspace-group-label"
                  data-first={index === 0 || undefined}
                  level={3}
                  size="dense"
                  tone="quiet"
                  label={group.label}
                  count={group.start === undefined ? group.ids.length : undefined}
                />
                {group.start !== undefined && view.channelId !== undefined ? (
                  <CoordinatorStart
                    channelId={view.channelId}
                    conversationId={group.start}
                    tabStop={tabStop === group.start}
                  />
                ) : null}
                {group.ids.length > 0 ? (
                  <VirtualStack
                    items={group.ids}
                    getKey={identity}
                    scrollRef={listRef}
                    estimate={summarized ? 56 : 44}
                    overscan={400}
                    holdEnd={alwaysHoldEnd}
                    keep={kept}
                    rowClassName="workspace-session-slot"
                  >
                    {(sessionId) => (
                      <SessionRow
                        sessionId={sessionId}
                        tabStop={sessionId === tabStop}
                        summarized={summarized}
                      />
                    )}
                  </VirtualStack>
                ) : null}
              </div>
            )
          })}
          {query ? null : <TerminalRows channelId={view.channelId} />}
        </div>
      </div>
    </section>
  )
})

const SessionRow = memo(function SessionRow({
  sessionId,
  tabStop,
  summarized,
}: {
  sessionId: string
  tabStop: boolean
  summarized: boolean
}) {
  const session = useWorkspaceSelector((state) => selectSession(state, sessionId))
  const open = usePaintedWithPanes(
    (state) => selectShownSessionIds(state).includes(sessionId),
    listPaintFrame,
  )
  const selected = usePaintedWithPanes(
    (state) => selectFocusedSessionId(state) === sessionId,
    listPaintFrame,
  )
  const actions = useOpenFromRow()
  const row = useSessionRowActions(sessionId)
  const [more, setMore] = useState(false)
  if (!session) return null
  return (
    <ContextMenu onOpenChange={row.onMenuOpen}>
      <ContextMenuTrigger asChild disabled={row.renaming}>
        <ListRow
          ref={row.ref}
          role="option"
          tabIndex={tabStop ? 0 : -1}
          aria-selected={selected}
          data-session-row={session.id}
          {...(row.renaming ? {} : chatCard(session.id, "side"))}
          className="workspace-session"
          selected={selected}
          unread={session.unread}
          data-open={open || undefined}
          data-renaming={row.renaming || undefined}
          data-actions={more || undefined}
          data-drag-item={paneItemKey(sessionItem(session.id))}
          onClick={(event) => {
            if (!row.renaming) actions.activate(event, session.id)
          }}
          onKeyDown={(event) => {
            if (event.key !== "Enter" || row.renaming) return
            event.preventDefault()
            actions.activate(event, session.id)
          }}
          leading={<AgentTile model={session.model} size={22} />}
          marker={session.unread ? <StatusGlyph status="unread" flush /> : null}
          title={row.title(session.title)}
          trailing={
            <>
              <ChatSign sessionId={session.id} />
              <SessionTime at={session.updatedAt} />
              {row.renaming ? null : (
                <SessionRowButtons
                  sessionId={session.id}
                  title={session.title}
                  more={more}
                  onMore={(next) => {
                    setMore(next)
                    row.onMenuOpen(next)
                  }}
                  items={row.items}
                  onCloseAutoFocus={row.onCloseAutoFocus}
                />
              )}
            </>
          }
          description={
            !summarized || sameWords(session.title, session.preview)
              ? null
              : session.preview
          }
        />
      </ContextMenuTrigger>
      <ContextMenuContent onCloseAutoFocus={row.onCloseAutoFocus}>
        <SessionMenuItems sessionId={session.id} {...row.items} />
      </ContextMenuContent>
    </ContextMenu>
  )
})

function CoordinatorStart({
  channelId,
  conversationId,
  tabStop,
}: {
  channelId: string
  conversationId: string
  tabStop: boolean
}) {
  const dispatch = useWorkspaceDispatch()
  const model = useWorkspaceSelector(
    (state) => selectChannel(state, channelId)?.defaults?.model,
  )
  const selected = usePaintedWithPanes(
    (state) => selectFocusedSessionId(state) === conversationId,
    listPaintFrame,
  )
  const besideKey = useBesideKey()
  const open = (event: { metaKey: boolean; ctrlKey: boolean }) =>
    dispatch(openChannel({ channelId, beside: besideKey.asks(event) }))
  return (
    <ListRow
      role="option"
      tabIndex={tabStop ? 0 : -1}
      aria-selected={selected}
      data-coordinator-start={conversationId}
      className="workspace-session"
      selected={selected}
      onClick={open}
      onKeyDown={(event) => {
        if (event.key !== "Enter") return
        event.preventDefault()
        open(event)
      }}
      leading={model ? <AgentTile model={model} size={22} /> : undefined}
      title="Coordinator"
      description="Starts with your first message."
    />
  )
}

function SessionRowButtons({
  sessionId,
  title,
  more,
  onMore,
  items,
  onCloseAutoFocus,
}: {
  sessionId: string
  title: string
  more: boolean
  onMore: (open: boolean) => void
  items: SessionRowActions["items"]
  onCloseAutoFocus: (event: Event) => void
}) {
  const dispatch = useWorkspaceDispatch()
  const begun = useWorkspaceSelector((state) => {
    const session = selectSession(state, sessionId)
    return session !== undefined && knownToSource(session)
  })
  const stop = (event: { stopPropagation: () => void }) => event.stopPropagation()
  return (
    <span
      className="workspace-session-actions"
      aria-hidden="true"
      onClick={stop}
      onDoubleClick={stop}
      onKeyDown={stop}
      onPointerDown={stop}
    >
      <IconButton
        icon="archive"
        label="Archive"
        size="sm"
        tabIndex={-1}
        disabled={!begun}
        aria-label={`Archive ${title}`}
        data-session-action="archive"
        onClick={() => void dispatch(archiveSession({ sessionId, initiator: "person" }))}
      />
      <DropdownMenu open={more} onOpenChange={onMore}>
        <DropdownMenuTrigger asChild>
          <IconButton
            icon="moreHorizontal"
            label="More"
            size="sm"
            tabIndex={-1}
            aria-label={`More for ${title}`}
            data-session-action="more"
          />
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" onCloseAutoFocus={onCloseAutoFocus}>
          <SessionMenuItems sessionId={sessionId} navigation={false} {...items} />
        </DropdownMenuContent>
      </DropdownMenu>
    </span>
  )
}

function SessionTime({ at }: { at: number }) {
  const now = useNow(30_000)
  return <time>{sessionTime(at, now)}</time>
}
