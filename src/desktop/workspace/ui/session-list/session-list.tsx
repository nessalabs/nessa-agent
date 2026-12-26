import { memo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from "react"
import { EmptyState } from "@nessa-ui/react/empty-state"
import { GroupHeader } from "@nessa-ui/react/group-header"
import { SearchField } from "@nessa-ui/react/search-field"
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
import { CloudSign } from "../chrome/cloud-sign"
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

/**
 * The middle column: what the sidebar chose — a channel's sessions, or every
 * session in one state — its coordinator first, then its pinned ones, then grouped "Needs you",
 * "Running", "Earlier", with a search over them. A row in Needs you is a row
 * like any other: what it asks is answered in its chat. Arrow keys walk the
 * list and open as they go, like Mail's message list. A new session appears here with its first message.
 */
export const SessionList = memo(function SessionList() {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const frame = useWorkspaceFrame()
  const open = useWorkspaceSelector(selectSessionListOpen)
  const view = useWorkspaceSelector(selectView)
  const channel = useWorkspaceSelector((state) => selectChannel(state, view.channelId))
  // The search is the view's (`SessionView.query`): what it hides is not
  // asked about from the list. Choosing another channel starts it afresh.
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
  // The coordinator's row not yet begun is one of the rows: focus goes to it
  // when the last session beside it leaves.
  useRowFocusKept(listRef, "[data-session-row], [data-coordinator-start]")
  const title = channel?.name ?? ""
  const ordered = groups.flatMap((group) => group.ids)
  // A coordinator not yet begun is a row of its own: the list is not empty,
  // and the keys walk it with the sessions, first.
  const start = groups.find((group) => group.start !== undefined)?.start
  const walked = start === undefined ? ordered : [start, ...ordered]
  // One row takes Tab: the open one, or the first when none here is open.
  // The frame after the boxes, so the fold does not render this list.
  const focusedId = usePaintedWithPanes(selectFocusedSessionId, listPaintFrame)
  const tabStop = focusedId && walked.includes(focusedId) ? focusedId : walked[0]

  // ↑ and ↓ walk the list, Home and End go to its ends, each opening as it
  // goes; the context-menu key opens the focused row's menu.
  const onKeyDown = (event: ReactKeyboardEvent<HTMLDivElement>) => {
    // A row's menu is drawn elsewhere and React carries its keys up here
    // anyway: only keys pressed on a row walk the list.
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
    listRef.current?.querySelector<HTMLElement>(`[${row}="${CSS.escape(next)}"]`)?.focus()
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
              label="New Chat"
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
              // With a query, Escape clears it and goes no further: a widget
              // in the window is left only by the next one (ADR 326). The
              // field sees this preventDefault and leaves the clear to us.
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
              // The composer beside the list already starts one.
              title={query ? "No chats match" : "No chats yet"}
            />
          ) : null}
          {/* Each group is a listbox of its sessions. */}
          {groups.map((group, index) => (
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
              {/* The kit caption is a heading. Hidden here, so the group
                  exposes its rows; its name keeps the count the heading
                  would have said. */}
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
              {group.ids.map((sessionId) => (
                <SessionRow
                  key={sessionId}
                  sessionId={sessionId}
                  tabStop={sessionId === tabStop}
                  summarized={group.id === "needs-you" || group.id === "coordinator"}
                />
              ))}
            </div>
          ))}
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
  /** Whether the row is the list's one Tab stop. */
  tabStop: boolean
  /**
   * Whether the row says what was said last, under its title: only where the
   * person is asked for something (Needs you), and for the channel's
   * coordinator, whose last word is its one-line status. Every other row is one line,
   * title and time, so a column holds many sessions at a glance.
   */
  summarized: boolean
}) {
  const session = useWorkspaceSelector((state) => selectSession(state, sessionId))
  // With the list's measure, the frame after the boxes, so the fold does not
  // restyle the row.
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
  // The row's "More" menu: while it is open its buttons stay, as on hover.
  const [more, setMore] = useState(false)
  if (!session) return null
  return (
    <ContextMenu onOpenChange={row.onMenuOpen}>
      {/* Archive and More show under the pointer; right-click opens the row's
          menu, which holds Archive and Delete too. A sideways swipe over a
          row does nothing. */}
      {/* Not while renaming: right-click in the field is its own editing menu. */}
      <ContextMenuTrigger asChild disabled={row.renaming}>
        <ListRow
          ref={row.ref}
          role="option"
          tabIndex={tabStop ? 0 : -1}
          aria-selected={selected}
          data-session-row={session.id}
          className="workspace-session"
          selected={selected}
          unread={session.unread}
          data-open={open || undefined}
          data-renaming={row.renaming || undefined}
          data-actions={more || undefined}
          // Carried by the pointer to a pane (`split-panes/adapters/dom/drag.ts`).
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
              <CloudSign sessionId={session.id} />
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
          // A short first message is the title too; it is said once.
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

/**
 * The channel's coordinator before its chat has begun, where its row will
 * be: always at the top, so the channel has one place to say what it needs.
 * Opening it opens that chat's first message; the row becomes the chat's own
 * with what is said there.
 */
function CoordinatorStart({
  channelId,
  conversationId,
  tabStop,
}: {
  channelId: string
  conversationId: string
  /** Whether the row is the list's one Tab stop. */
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
  // ⌘ with it opens beside, as it does on every other row.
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

/**
 * What a row shows under the pointer, in its time's place: Archive, and "More",
 * which opens the row's menu less the ways to open it. Pointer conveniences:
 * out of the Tab order, since the context-menu key opens the same menu from
 * the row. Nothing pressed here, the menu's items included (React carries
 * them up through the portal), reaches the row: it would open the session.
 */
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
      // The row's menu (right-click, the context-menu key) holds the same,
      // for the keys and assistive technology; these are the pointer's.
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
