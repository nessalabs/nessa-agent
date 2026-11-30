import {
  memo,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from "react"
import { Button } from "@nessa-ui/react/button"
import { VirtualList } from "@nessa-ui/react/virtual-list"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { openChannel, openChannelCreation } from "../../workspace/adapters/store/commands"
import {
  selectFocusedPaneKey,
  selectFocusedSessionId,
} from "../../workspace/adapters/store/selectors"
import {
  agentsNarrowWidth,
  currentRow,
  showsChat,
  type AgentRow,
  type AgentsFilter,
} from "../model/agents-place"
import { selectAgentRows } from "../adapters/store/agents-rows"
import { issuesActions } from "../adapters/store/issues-store"
import { useAge } from "./issue-card"
import { NeedsYouMark } from "./issue-glyphs"
import { ThreadAvatar } from "./thread-avatar"
import { useWidth } from "./use-width"

export const agentRowHeight = 58

const overscan = 6

export function AgentsPlace({
  entry,
  opened,
  panes,
}: {
  entry: { readonly filter: AgentsFilter }
  opened: boolean
  panes: ReactNode
}) {
  const filter = entry.filter
  const rows = useWorkspaceSelector((state) => selectAgentRows(state, filter))
  const focused = useWorkspaceSelector(selectFocusedSessionId)
  const dispatch = useWorkspaceDispatch()
  const current = currentRow(rows, focused)
  const { ref, width } = useWidth()
  const narrow = width !== null && width < agentsNarrowWidth
  const paneFocused = useWorkspaceSelector(selectFocusedPaneKey) !== null
  const chat = showsChat(narrow, opened, paneFocused)
  const choose = (row: AgentRow, beside: boolean) => {
    dispatch(openChannel({ channelId: row.project, beside }))
  }
  return (
    <div
      ref={ref}
      className="issues-agents"
      data-narrow={narrow || undefined}
      data-shows={narrow ? (chat ? "chat" : "list") : "both"}
    >
      {!narrow || !chat ? (
        <aside className="issues-agents-list" aria-label="Agents">
          <header className="issues-agents-head">
            <h1>{filter === "needsYou" ? "Needs you" : "Agents"}</h1>
            <span className="issues-spacer" />
            <Button
              variant="plain"
              size="icon-sm"
              aria-label="New project"
              title="New project"
              onClick={() => dispatch(openChannelCreation())}
            >
              <DesktopIcon name="add" />
            </Button>
          </header>
          <AgentRows filter={filter} rows={rows} current={current} onChoose={choose} />
        </aside>
      ) : null}
      {chat ? (
        <section className="issues-agents-chat">
          {narrow ? (
            <div className="issues-back">
              <Button
                variant="plain"
                size="28"
                onClick={() => dispatch(issuesActions.agentsBack())}
              >
                <DesktopIcon name="chevronLeft" />
                Agents
              </Button>
            </div>
          ) : null}
          {panes}
        </section>
      ) : null}
    </div>
  )
}

function AgentRows({
  filter,
  rows,
  current,
  onChoose,
}: {
  filter: AgentsFilter
  rows: readonly AgentRow[]
  current: string | null
  onChoose: (row: AgentRow, beside: boolean) => void
}) {
  const box = useRef<HTMLDivElement>(null)
  const list = useRef<HTMLElement>(null)
  const [height, setHeight] = useState(480)
  const [active, setActive] = useState<string | null>(current)
  useEffect(() => {
    if (current !== null) setActive(current)
  }, [current])
  useEffect(() => {
    const element = box.current
    if (!element) return
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setHeight(Math.max(agentRowHeight, Math.floor(entry.contentRect.height)))
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [])
  const activeIndex = rows.findIndex((row) => row.project === active)
  const step = (by: number) => {
    if (rows.length === 0) return
    const index = Math.min(rows.length - 1, Math.max(0, activeIndex + by))
    const next = rows[index]
    if (!next) return
    setActive(next.project)
    const element = list.current
    if (!element) return
    const at = index * agentRowHeight
    if (at < element.scrollTop) element.scrollTop = at
    else if (at + agentRowHeight > element.scrollTop + element.clientHeight)
      element.scrollTop = at + agentRowHeight - element.clientHeight
  }
  const onKeyDown = (event: KeyboardEvent) => {
    if (event.altKey || event.ctrlKey) return
    if (event.metaKey && event.key !== "Enter") return
    if (event.key === "j" || event.key === "ArrowDown") step(1)
    else if (event.key === "k" || event.key === "ArrowUp") step(-1)
    else if (event.key === "Enter" && activeIndex >= 0)
      onChoose(rows[activeIndex] as AgentRow, event.metaKey)
    else return
    event.preventDefault()
  }
  return (
    <div
      ref={box}
      className="issues-agents-rows"
      role="listbox"
      aria-label="Coordinators"
      aria-activedescendant={activeIndex >= 0 ? `agent-row-${activeIndex}` : undefined}
      tabIndex={0}
      onKeyDown={onKeyDown}
    >
      {rows.length === 0 ? (
        <p className="issues-agents-empty">
          {filter === "needsYou" ? "Nothing needs you." : "No projects yet."}
        </p>
      ) : null}
      <VirtualList
        ref={list}
        items={rows}
        getKey={(row) => row.project}
        rowHeight={agentRowHeight}
        height={height}
        overscan={overscan}
        tabIndex={-1}
      >
        {(row, index) => (
          <AgentRowView
            row={row}
            index={index}
            current={row.project === current}
            active={row.project === active}
            onChoose={onChoose}
            onActive={setActive}
          />
        )}
      </VirtualList>
    </div>
  )
}

const AgentRowView = memo(function AgentRowView({
  row,
  index,
  current,
  active,
  onChoose,
  onActive,
}: {
  row: AgentRow
  index: number
  current: boolean
  active: boolean
  onChoose: (row: AgentRow, beside: boolean) => void
  onActive: (project: string) => void
}) {
  const age = useAge(row.updatedAt)
  return (
    <div className="issues-agent-cell">
      <div
        id={`agent-row-${index}`}
        role="option"
        aria-selected={current}
        aria-current={current || undefined}
        className="issues-agent-row"
        data-agent-row={row.project}
        data-active={active || undefined}
        data-group={row.group}
        onClick={(event) => {
          onActive(row.project)
          onChoose(row, event.metaKey)
        }}
      >
        <ThreadAvatar
          sessionId={row.coordinatorId}
          name={row.name}
          className="issues-agent-avatar"
          working={row.status === "running"}
        />
        <span className="issues-agent-main">
          <span className="issues-agent-top">
            <span className="issues-agent-name" data-unread={row.unread || undefined}>
              {row.name}
            </span>
            {row.begun ? <span className="issues-agent-when">{age}</span> : null}
          </span>
          <span className="issues-agent-preview">
            {row.group === "needsYou" ? <NeedsYouMark /> : null}
            <span className="issues-agent-line">
              {row.begun ? row.preview : "Starts with your first message."}
            </span>
          </span>
        </span>
      </div>
    </div>
  )
})
