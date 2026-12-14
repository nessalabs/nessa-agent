import {
  useId,
  useImperativeHandle,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type Ref,
} from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import type { BrowserControls } from "../../browser/browser-view"
import { templateOf, useSearchEngine } from "../../browser/search-engine"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { ListRow } from "../../ui/list-row"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import { AgentTile } from "../../workspace/ui/chrome/agent-tile"
import { terminalAgentOf } from "../../workspace/model/terminal"
import { TerminalIcon } from "../../workspace/ui/terminals/terminal-icon"
import { useTerminalSource } from "../../workspace/ui/terminals/terminal-source"
import { useOpenTerminal } from "../../workspace/ui/terminals/use-open-terminal"
import { boardCards, shownStatus } from "../model/issue-copy"
import { newTabRows, type NewTabRow } from "../model/new-tab"
import type { NewTabChoice } from "../model/project-tabs"
import { leadOf } from "../adapters/store/project-tabs-root"
import { modelsWhere } from "../../workspace/application/workspace-state"
import { chooseInNewTab, newChatInNewTab } from "../adapters/store/project-tabs-commands"
import {
  issuesActions,
  selectIssuesShown,
  selectProjectCopy,
  selectProjectTabs,
  type IssuesState,
} from "../adapters/store/issues-store"
import { PlaceGlyph } from "./issue-glyphs"
import "./new-tab.css"

export function NewTab({
  project,
  tab,
  query,
  controlRef,
}: {
  project: string
  tab: string
  query: string
  controlRef?: Ref<BrowserControls>
}) {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const sessions = useWorkspaceSelector((root) => root.workspace.sessions)
  const terminals = useWorkspaceSelector((root) => root.workspace.terminals)
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const models = useWorkspaceSelector((root) => modelsWhere(root.workspace, project))
  const terminalSource = useTerminalSource()
  const openTerminal = useOpenTerminal()
  const openTasks = useOpenTasks(project)
  const [at, setAt] = useState(0)
  const [openingTerminal, setOpeningTerminal] = useState(false)
  const openingTerminalRef = useRef(false)
  const openingTokenRef = useRef(0)
  const mountedRef = useRef(true)
  useLayoutEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
    }
  }, [])
  const field = useRef<HTMLInputElement>(null)
  const list = useId()
  useImperativeHandle(
    controlRef,
    () => ({
      focusAddress() {
        field.current?.focus()
        field.current?.select()
      },
    }),
    [],
  )
  const all = useMemo(() => Object.values(sessions), [sessions])
  const allTerminals = useMemo(() => Object.values(terminals), [terminals])
  const [engine] = useSearchEngine()
  const rows = useMemo(
    () =>
      newTabRows(all, {
        project,
        lead,
        query,
        models,
        terminals: allTerminals,
        template: templateOf(engine),
      }),
    [all, allTerminals, project, lead, query, models, engine],
  )
  const shown = Math.min(at, Math.max(rows.length - 1, 0))
  const choose = (choice: NewTabChoice) => dispatch(chooseInNewTab(project, tab, choice))
  const pick = (row: NewTabRow) =>
    choose(
      row.kind === "chat"
        ? { kind: "chat", sessionId: row.sessionId }
        : row.kind === "terminal"
          ? { kind: "terminal", terminalId: row.terminalId }
          : { kind: "browser", url: row.url },
    )
  const rowId = (index: number) => `${list}-${index}`
  return (
    <div className="project-new-tab" data-tab={tab}>
      <div className="project-new-tab-in">
        <SearchField
          ref={field}
          autoFocus
          size="lg"
          className="project-new-tab-field"
          aria-label="Search chats or enter a web address"
          placeholder="Search chats or enter a web address"
          role="combobox"
          aria-expanded={rows.length > 0}
          aria-controls={list}
          aria-autocomplete="list"
          aria-activedescendant={rows.length > 0 ? rowId(shown) : undefined}
          value={query}
          onValueChange={(value) => {
            dispatch(issuesActions.newTabTyped({ project, tab, query: value }))
            setAt(0)
          }}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing || event.keyCode === 229) return
            if (event.key === "ArrowDown" || event.key === "ArrowUp") {
              if (rows.length === 0) return
              event.preventDefault()
              const step = event.key === "ArrowDown" ? 1 : -1
              setAt((shown + step + rows.length) % rows.length)
            } else if (event.key === "Enter") {
              const row = rows[shown]
              if (!row) return
              event.preventDefault()
              pick(row)
            }
          }}
        />
        {rows.length > 0 ? (
          <div
            id={list}
            role="listbox"
            aria-label="Results"
            className="project-new-tab-rows"
          >
            {rows.map((row, index) => (
              <ResultRow
                key={
                  row.kind === "chat"
                    ? `chat:${row.sessionId}`
                    : row.kind === "terminal"
                      ? `terminal:${row.terminalId}`
                      : row.kind
                }
                id={rowId(index)}
                row={row}
                selected={index === shown}
                onPick={() => pick(row)}
                onPoint={() => setAt(index)}
              />
            ))}
          </div>
        ) : (
          <section className="project-new-tab-open" aria-label="Open">
            <h2 className="project-new-tab-head">Open</h2>
            <div className="project-new-tab-tiles">
              <Tile
                icon={<PlaceGlyph name="issues" />}
                label="Tasks"
                detail={`${openTasks} open`}
                onOpen={() => choose({ kind: "tasks" })}
              />
              <Tile
                icon={<DesktopIcon name="search" />}
                label="Chats"
                onOpen={() => choose({ kind: "chats" })}
              />
              <Tile
                icon={<DesktopIcon name="library" />}
                label="Artifacts"
                onOpen={() => choose({ kind: "artifacts" })}
              />
              <Tile
                icon={<DesktopIcon name="newSession" />}
                label="New chat"
                onOpen={() => dispatch(newChatInNewTab(project, tab))}
              />
              {terminalSource ? (
                <Tile
                  icon={<DesktopIcon name="terminal" />}
                  label="Terminal"
                  disabled={openingTerminal}
                  onOpen={() => {
                    if (openingTerminalRef.current) return
                    const token = (openingTokenRef.current += 1)
                    openingTerminalRef.current = true
                    setOpeningTerminal(true)
                    openTerminal({
                      channelId: project,
                      isCurrent: () => {
                        if (!mountedRef.current) return false
                        const state = store.getState() as unknown as {
                          issues: IssuesState
                        }
                        const activeShown = selectIssuesShown(state)
                        return (
                          activeShown.kind === "project" &&
                          activeShown.project === project &&
                          selectProjectTabs(state, project).front === tab
                        )
                      },
                      show: (terminalId) =>
                        dispatch(
                          chooseInNewTab(project, tab, {
                            kind: "terminal",
                            terminalId,
                          }),
                        ),
                      onSettled: () => {
                        if (openingTokenRef.current !== token || !mountedRef.current)
                          return
                        openingTerminalRef.current = false
                        setOpeningTerminal(false)
                      },
                    })
                  }}
                />
              ) : null}
              <Tile
                icon={<DesktopIcon name="site" />}
                label="Browser"
                onOpen={() => choose({ kind: "browser", url: "" })}
              />
            </div>
          </section>
        )}
      </div>
    </div>
  )
}

const openStatuses = new Set(["backlog", "todo", "working", "review"])

function useOpenTasks(project: string): number {
  const copy = useWorkspaceSelector((root) =>
    selectProjectCopy(root as unknown as { issues: IssuesState }, project),
  )
  return useMemo(
    () =>
      boardCards(copy).filter((card) => openStatuses.has(shownStatus(copy, card))).length,
    [copy],
  )
}

function Tile({
  icon,
  label,
  detail,
  disabled,
  onOpen,
}: {
  icon: ReactNode
  label: string
  detail?: string
  disabled?: boolean
  onOpen: () => void
}) {
  return (
    <button
      type="button"
      className="project-new-tab-tile"
      disabled={disabled}
      onClick={onOpen}
    >
      <span className="project-new-tab-tile-icon">{icon}</span>
      <span className="project-new-tab-tile-label">{label}</span>
      {detail ? <span className="project-new-tab-tile-detail">{detail}</span> : null}
    </button>
  )
}

function ResultRow({
  id,
  row,
  selected,
  onPick,
  onPoint,
}: {
  id: string
  row: NewTabRow
  selected: boolean
  onPick: () => void
  onPoint: () => void
}) {
  const session = useWorkspaceSelector((root) =>
    row.kind === "chat" && Object.hasOwn(root.workspace.sessions, row.sessionId)
      ? root.workspace.sessions[row.sessionId]
      : undefined,
  )
  const terminal = useWorkspaceSelector((root) =>
    row.kind === "terminal" && Object.hasOwn(root.workspace.terminals, row.terminalId)
      ? root.workspace.terminals[row.terminalId]
      : undefined,
  )
  const title =
    row.kind === "chat"
      ? session?.title.trim()
        ? session.title
        : "New chat"
      : row.kind === "terminal"
        ? terminal?.title.trim()
          ? terminal.title
          : "Terminal"
        : row.kind === "site"
          ? `Open ${hostOf(row.url)}`
          : `Search the web for “${row.query}”`
  return (
    <ListRow
      id={id}
      role="option"
      aria-selected={selected}
      selected={selected}
      className="project-new-tab-row"
      data-row={row.kind}
      leading={
        row.kind === "chat" ? (
          session ? (
            <AgentTile model={session.model} size={18} />
          ) : (
            <DesktopIcon name="newSession" />
          )
        ) : row.kind === "terminal" ? (
          <TerminalIcon agent={terminalAgentOf(terminal)} size={18} />
        ) : (
          <DesktopIcon name="site" />
        )
      }
      title={title}
      meta={row.kind === "site" ? row.url : undefined}
      onMouseMove={selected ? undefined : onPoint}
      onMouseDown={(event) => event.preventDefault()}
      onClick={onPick}
    />
  )
}

function hostOf(url: string): string {
  return URL.canParse(url) ? new URL(url).host : url
}
