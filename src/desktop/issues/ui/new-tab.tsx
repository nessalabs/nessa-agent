import {
  useContext,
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
import { engineLabel, templateOf, useSearchEngine } from "../../browser/search-engine"
import { listHistory, listenHistory, type VisitRow } from "../../browser/browser-everyday"
import { browserFavicons } from "../../browser/favicon-cache"
import { useNewTabRecentsPreference } from "../../adapters/window-preferences"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { ListRow } from "../../ui/list-row"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import { appName } from "../../installed-apps/model/app-name"
import { InstalledAppsContext } from "../../installed-apps/ui/installed-apps-context"
import { AppIcon } from "../../ui/app-face/app-icon"
import { AgentTile } from "../../workspace/ui/chrome/agent-tile"
import { terminalAgentOf } from "../../workspace/model/terminal"
import { TerminalIcon } from "../../workspace/ui/terminals/terminal-icon"
import { useTerminalSource } from "../../workspace/ui/terminals/terminal-source"
import { useOpenTerminal } from "../../workspace/ui/terminals/use-open-terminal"
import { boardCards, shownStatus } from "../model/issue-copy"
import { newTabRows, type NewTabRow } from "../model/new-tab"
import type { NewTabChoice } from "../model/project-tabs"
import { channelOfPlace, leadOf } from "../adapters/store/project-tabs-root"
import { modelsWhere } from "../../workspace/application/workspace-state"
import {
  askInNewChat,
  chooseInNewTab,
  newChatInNewTab,
} from "../adapters/store/project-tabs-commands"
import {
  issuesActions,
  selectIssuesShown,
  selectProjectCopy,
  selectProjectTabs,
  type IssuesState,
} from "../adapters/store/issues-store"
import { PlaceGlyph } from "./issue-glyphs"
import { Kbd } from "@nessa-ui/react/kbd"
import { isGeneral } from "../model/general-tabs"
import { spaceOf } from "../model/space"
import { OwnChats } from "./own-chats"
import { pageNames, useSidebarView } from "../../workspace"
import { useHandoffs } from "../../workspace/ui/handover/use-handoffs"
import { selectMayOpen } from "../adapters/store/places-slice"
import { useIssuesSelector } from "./issues-selector"
import { useStartChat } from "./use-start-chat"
import "./new-tab.css"
import { composing } from "../../ui/composing"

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
  const startChat = useStartChat()
  const store = useWorkspaceStore()
  const sessions = useWorkspaceSelector((root) => root.workspace.sessions)
  const terminals = useWorkspaceSelector((root) => root.workspace.terminals)
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const channel = useIssuesSelector((root) =>
    channelOfPlace(root as unknown as PlacesRoot, project),
  )
  const models = useWorkspaceSelector((root) => modelsWhere(root.workspace, channel))
  const terminalSource = useTerminalSource()
  const openTerminal = useOpenTerminal()
  const openTasks = useOpenTasks(project)
  const sidebar = useSidebarView()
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
  const visits = useVisits(query)
  const [showRecents] = useNewTabRecentsPreference()
  const recent = useVisits("")
  const general = isGeneral(project)
  const inApp = spaceOf(project).kind === "app"
  const listsTasks = useIssuesSelector((root) => selectMayOpen(root, project, "tasks"))
  const { listing } = useContext(InstalledAppsContext)
  const apps =
    spaceOf(project).kind === "project" && listing.kind === "ready"
      ? listing.apps
          .filter((app) => app.mountedSidebar === true)
          .map((app) => ({ appId: app.pluginId, name: appName(app.pluginId) }))
      : []
  const words = general
    ? "Ask anything or enter a web address"
    : "Search chats or enter a web address"
  const handoffs = useHandoffs(inApp ? null : channel)
  const listsArtifacts = useIssuesSelector((root) =>
    selectMayOpen(root, project, "artifacts"),
  )
  const rows = useMemo(
    () =>
      askFirst(
        general,
        newTabRows(all, {
          channel,
          lead,
          query,
          models,
          terminals: allTerminals,
          template: templateOf(engine),
          visits,
        }),
      ),
    [general, all, allTerminals, channel, lead, query, models, engine, visits],
  )
  const shown = Math.min(at, Math.max(rows.length - 1, 0))
  const choose = (choice: NewTabChoice) => dispatch(chooseInNewTab(project, tab, choice))
  const pick = (row: NewTabRow) => {
    if (row.kind === "ask") {
      startChat(askInNewChat(project, row.query, tab))
      return
    }
    choose(
      row.kind === "chat"
        ? { kind: "chat", sessionId: row.sessionId }
        : row.kind === "terminal"
          ? { kind: "terminal", terminalId: row.terminalId }
          : { kind: "browser", url: row.url },
    )
  }
  const rowId = (index: number) => `${list}-${index}`
  return (
    <div className="project-new-tab" data-tab={tab}>
      <div className="project-new-tab-in">
        <div className="project-new-tab-panel" data-open={rows.length > 0 || undefined}>
          <SearchField
            ref={field}
            autoFocus
            size="lg"
            className="project-new-tab-field"
            aria-label={general ? "Ask anything" : words}
            placeholder={words}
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
              if (composing(event)) return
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
                        : row.kind === "visit"
                          ? `visit:${row.url}`
                          : row.kind
                  }
                  id={rowId(index)}
                  row={row}
                  engine={engineLabel(engine)}
                  selected={index === shown}
                  onPick={() => pick(row)}
                  onPoint={() => setAt(index)}
                />
              ))}
            </div>
          ) : null}
        </div>
        {rows.length > 0 ? null : (
          <section className="project-new-tab-open" aria-label="Open">
            <h2 className="project-new-tab-head">Open</h2>
            <div className="project-new-tab-tiles" data-in-app={inApp || undefined}>
              {general ? (
                <>
                  <Tile
                    icon={<DesktopIcon name="search" />}
                    label="Chats"
                    onOpen={() => choose({ kind: "chats" })}
                  />
                  <Tile
                    icon={<PlaceGlyph name="issues" />}
                    label="Tasks"
                    onOpen={() => {
                      sidebar?.dispatch({ type: "workspaceMoved" })
                      dispatch(issuesActions.allShown())
                    }}
                  />
                </>
              ) : (
                <>
                  {listsTasks ? (
                    <Tile
                      icon={<PlaceGlyph name="issues" />}
                      label="Tasks"
                      count={openTasks}
                      onOpen={() => choose({ kind: "tasks" })}
                    />
                  ) : null}
                  <Tile
                    icon={<DesktopIcon name="search" />}
                    label="Chats"
                    onOpen={() => choose({ kind: "chats" })}
                  />
                </>
              )}
              <Tile
                icon={<DesktopIcon name="steps" />}
                label="Workflows"
                onOpen={() => choose({ kind: "workflows" })}
              />
              {handoffs.isShown ? (
                <Tile
                  icon={<DesktopIcon name="handOff" />}
                  label={pageNames.handoffs}
                  count={handoffs.waiting}
                  counted="waiting"
                  onOpen={() => choose({ kind: "handoffs" })}
                />
              ) : null}
              <Tile
                icon={<DesktopIcon name="library" />}
                label="Artifacts"
                onOpen={() =>
                  listsArtifacts
                    ? choose({ kind: "artifacts" })
                    : sidebar?.dispatch({ type: "showLibrary" })
                }
              />
              <Tile
                icon={<DesktopIcon name="newSession" />}
                label="New chat"
                onOpen={() =>
                  general
                    ? field.current?.focus()
                    : startChat(newChatInNewTab(project, tab))
                }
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
                      channelId: channelOfPlace(
                        store.getState() as unknown as PlacesRoot,
                        project,
                      ),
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
            {apps.length > 0 ? (
              <>
                <h2 className="project-new-tab-head">Apps</h2>
                <div className="project-new-tab-tiles" data-apps>
                  {apps.map(({ appId, name }) => (
                    <Tile
                      key={appId}
                      icon={<AppIcon appId={appId} name={name} />}
                      label={name}
                      title={name}
                      onOpen={() =>
                        choose({ kind: "view", view: { appId, at: null, title: name } })
                      }
                    />
                  ))}
                </div>
              </>
            ) : null}
            {inApp ? (
              <OwnChats
                project={channel}
                onOpen={(sessionId) => choose({ kind: "chat", sessionId })}
              />
            ) : showRecents === "on" && recent.length > 0 ? (
              <>
                <h2 className="project-new-tab-head">Recent</h2>
                <div className="project-new-tab-recent">
                  {recent.slice(0, 6).map((visit) => (
                    <ListRow
                      key={visit.id}
                      as="button"
                      className="project-new-tab-row"
                      data-row="visit"
                      leading={<SiteIcon url={visit.url} />}
                      title={visit.title || hostOf(visit.url)}
                      meta={hostOf(visit.url)}
                      onClick={() => choose({ kind: "browser", url: visit.url })}
                    />
                  ))}
                </div>
              </>
            ) : null}
          </section>
        )}
      </div>
    </div>
  )
}

type PlacesRoot = Parameters<typeof channelOfPlace>[0]

function askFirst(general: boolean, rows: readonly NewTabRow[]): readonly NewTabRow[] {
  if (!general || rows[0]?.kind !== "search") return rows
  const ask = rows.find((row) => row.kind === "ask")
  return ask ? [ask, ...rows.filter((row) => row !== ask)] : rows
}

const openStatuses: ReadonlySet<string> = new Set([
  "backlog",
  "todo",
  "working",
  "review",
])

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

export function Tile({
  autoFocus,
  icon,
  label,
  title,
  count,
  counted = "open",
  disabled,
  onOpen,
}: {
  autoFocus?: boolean
  icon: ReactNode
  label: string
  title?: string
  count?: number
  counted?: "open" | "waiting"
  disabled?: boolean
  onOpen: () => void
}) {
  return (
    <button
      type="button"
      className="project-new-tab-tile"
      autoFocus={autoFocus}
      disabled={disabled}
      title={title}
      aria-label={count ? `${label}, ${count} ${counted}` : undefined}
      onClick={onOpen}
    >
      <span className="project-new-tab-tile-icon">
        {icon}
        {count ? (
          <span className="project-new-tab-tile-count nessa-count" aria-hidden="true">
            {count}
          </span>
        ) : null}
      </span>
      <span className="project-new-tab-tile-label">{label}</span>
    </button>
  )
}

function useVisits(query: string): readonly VisitRow[] {
  const [found, setFound] = useState<{ query: string; visits: readonly VisitRow[] }>({
    query: "",
    visits: [],
  })
  const [epoch, setEpoch] = useState(0)
  useLayoutEffect(() => {
    let live = true
    let stop: (() => void) | null = null
    void listenHistory(() => setEpoch((at) => at + 1)).then((off) => {
      if (live) stop = off
      else off()
    })
    return () => {
      live = false
      stop?.()
    }
  }, [])
  useLayoutEffect(() => {
    let live = true
    const wanted = query.trim()
    void listHistory(wanted).then((page) => {
      if (live) setFound({ query: wanted, visits: page?.rows.slice(0, 6) ?? [] })
    })
    return () => {
      live = false
    }
  }, [query, epoch])
  return found.query === query.trim() ? found.visits : []
}

function SiteIcon({ url }: { url: string }) {
  const favicon = browserFavicons.peek(url)
  return favicon ? (
    <img className="project-new-tab-favicon" src={favicon} alt="" />
  ) : (
    <DesktopIcon name="site" />
  )
}

function ResultRow({
  id,
  row,
  engine,
  selected,
  onPick,
  onPoint,
}: {
  id: string
  row: NewTabRow
  engine: string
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
          : row.kind === "visit"
            ? row.title || hostOf(row.url)
            : row.query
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
        ) : row.kind === "search" ? (
          <DesktopIcon name="search" />
        ) : row.kind === "ask" ? (
          <DesktopIcon name="newSession" />
        ) : (
          <SiteIcon url={row.url} />
        )
      }
      title={title}
      meta={
        row.kind === "site"
          ? row.url
          : row.kind === "visit"
            ? `— ${hostOf(row.url)}`
            : row.kind === "search"
              ? `— ${engine} search`
              : row.kind === "ask"
                ? "— Ask in a chat"
                : undefined
      }
      trailing={selected ? <Kbd className="project-new-tab-key">↵</Kbd> : undefined}
      onMouseMove={selected ? undefined : onPoint}
      onMouseDown={(event) => event.preventDefault()}
      onClick={onPick}
    />
  )
}

function hostOf(url: string): string {
  return URL.canParse(url) ? new URL(url).host : url
}
