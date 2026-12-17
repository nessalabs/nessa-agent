import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useReducer,
  useRef,
  useState,
  useSyncExternalStore,
  Suspense,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
  type RefObject,
} from "react"
import { useDispatch } from "react-redux"
import type { IssueCard } from "@nessa/client"
import {
  BrowserView,
  type BrowserControls,
  type BrowserLocation,
  type BrowserPicture,
} from "../../browser/browser-view"
import { agentTabActive, subscribeAgentTabs } from "../../browser/agent-activity"
import { browserFavicons } from "../../browser/favicon-cache"
import { useBrowserOverlay } from "../../browser/overlay-hold"
import { publishBrowserTabs } from "../../../host/window"
import { isMac } from "../../adapters/platform"
import { shortcutOf, useKeyBindings } from "../../adapters/key-bindings"
import { chordLabel } from "../../model/keyboard"
import { DesktopIcon } from "../../ui/icons/icon-provider"
import { tooltip } from "../../ui/tooltip"
import { useCloudBrowserSource } from "../../workspace/ui/chrome/cloud-browser-source"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import {
  selectWindowWidget,
  selectWorkspaceKeysSuspended,
} from "../../workspace/adapters/store/selectors"
import { shownStatus } from "../model/issue-copy"
import { leadTab, type ProjectTab } from "../model/project-tabs"
import { leadOf } from "../adapters/store/project-tabs-root"
import { closeTab, selectTab } from "../adapters/store/project-tabs-commands"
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
import { ProjectHistory } from "./project-history"
import { fitWidth, heldAfterClose, shownWidth, tabWidth } from "../model/tab-width"
import { NewTab } from "./new-tab"
import {
  closeKeys,
  keysFor,
  pageKeys,
  type TabCommand,
  type TabSurface,
} from "./tab-keys"

const projectArtifacts = lazySurface("Artifacts", loadProjectArtifacts)

function surfaceOf(page: HTMLElement | null): TabSurface {
  return page?.closest("[data-surface]")?.getAttribute("data-surface") === "browser"
    ? "browser"
    : "window"
}
import { AgentTile } from "../../workspace/ui/chrome/agent-tile"
import { terminalAgentOf } from "../../workspace/model/terminal"
import { TerminalIcon } from "../../workspace/ui/terminals/terminal-icon"
import { PopoverSurface } from "@nessa-ui/react/popover-surface"
import { noCard, shownTab, stepCard, tabCard } from "../model/tab-card"
import {
  stepTabPages,
  type TabPage,
  type TabPageEvent,
  type TabPages,
} from "../model/tab-pages"
import { loadProjectArtifacts } from "../../library"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import "./project-page.css"

type WithIssues = { issues: IssuesState }

function useIssuesSelector<T>(select: (state: WithIssues) => T): T {
  return useWorkspaceSelector((state) => select(state as unknown as WithIssues))
}

export function ProjectPage({ project, panes }: { project: string; panes: ReactNode }) {
  useFollowProject(project)
  const state = useIssuesSelector((root) => selectProjectTabs(root, project))
  const dispatch = useDispatch()
  const front = state.tabs.find((tab) => tab.id === state.front) ?? null
  useEffect(() => {
    const tabs = state.tabs.flatMap((tab) =>
      tab.kind === "browser"
        ? [
            {
              id: tab.id,
              title: tab.title ?? "",
              url: tab.url,
              front: tab.id === state.front,
              private: tab.private === true,
            },
          ]
        : [],
    )
    void publishBrowserTabs(project, tabs)
    return () => {
      void publishBrowserTabs(project, [])
    }
  }, [project, state.front, state.tabs])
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
  const [favicons, setFavicons] = useState<ReadonlyMap<string, string | null>>(
    () => new Map(),
  )
  const faviconMoved = useCallback((tab: string, icon: string | null | undefined) => {
    setFavicons((previous) => {
      if (icon === undefined ? !previous.has(tab) : previous.get(tab) === icon)
        return previous
      const next = new Map(previous)
      if (icon === undefined) next.delete(tab)
      else next.set(tab, icon)
      return next
    })
  }, [])
  const [pages, pageEvent] = useReducer(stepTabPages, new Map() as TabPages)
  const addresses = useRef(new Map<string, BrowserControls>())
  const addressRef = useCallback(
    (tab: string) => (controls: BrowserControls | null) => {
      if (controls) addresses.current.set(tab, controls)
      else addresses.current.delete(tab)
    },
    [],
  )
  const page = useRef<HTMLDivElement>(null)
  const [tabSurface, setTabSurface] = useState<TabSurface>("window")
  useLayoutEffect(() => setTabSurface(surfaceOf(page.current)), [])
  const workspaceDispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  useKeyBindings(
    keysFor(front?.kind ?? "lead", tabSurface),
    (command: TabCommand, event: globalThis.KeyboardEvent) => {
      const root = page.current
      const now = store.getState()
      if (
        !root ||
        root.closest("[inert]") ||
        document.querySelector('[aria-modal="true"]') ||
        selectWorkspaceKeysSuspended(now) ||
        selectWindowWidget(now) !== null
      )
        return false
      if (command === "newTab") dispatch(issuesActions.newTabAdded({ project }))
      else if (command === "closeTab") {
        if (event.repeat) return
        const live = selectProjectTabs(now as unknown as WithIssues, project)
        if (live.front === leadTab) return false
        const before = document.activeElement
        const held = before !== null && before !== document.body
        workspaceDispatch(closeTab(project, live.front))
        requestAnimationFrame(() => {
          const focused = document.activeElement
          if (!held || (focused && focused !== document.body && focused.isConnected))
            return
          root.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')?.focus()
        })
      } else addresses.current.get(state.front)?.focusAddress()
    },
    { over: true },
  )
  return (
    <div
      ref={page}
      className="project-page"
      data-project={project}
      data-front={front?.kind ?? "lead"}
    >
      <TabStrip
        project={project}
        tabs={state.tabs}
        front={state.front}
        favicons={favicons}
        pages={pages}
        prepareFront={() => addresses.current.get(state.front)?.prepareCover?.()}
        closeChord={chordLabel(closeKeys[tabSurface][0].chord, isMac)}
      />
      <div
        className="project-tab-body nessa-inset-panel"
        role="tabpanel"
        id={panelId(project)}
        aria-labelledby={tabId(project, state.front)}
      >
        {front === null || front.kind === "chat" || front.kind === "terminal" ? (
          <div className="project-chat">{panes}</div>
        ) : front.kind === "new" ? (
          <NewTab
            key={front.id}
            project={project}
            tab={front.id}
            query={front.query}
            controlRef={addressRef(front.id)}
          />
        ) : front.kind === "chats" ? (
          <ProjectChats project={project} peek={front.peek} panes={panes} />
        ) : front.kind === "artifacts" ? (
          <SurfaceBoundary place="inline">
            <Suspense fallback={null}>
              <projectArtifacts.Surface project={project} />
            </Suspense>
          </SurfaceBoundary>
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
        ) : front.kind === "history" ? (
          <ProjectHistory
            onOpen={(url) => dispatch(issuesActions.browserOpened({ project, url }))}
          />
        ) : null}
        {state.tabs.map((tab) =>
          tab.kind === "browser" ? (
            <BrowserTab
              key={tab.id}
              project={project}
              tab={tab}
              active={tab.id === state.front}
              onFavicon={faviconMoved}
              onPage={pageEvent}
              controlRef={addressRef(tab.id)}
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
  onFavicon,
  onPage,
  controlRef,
}: {
  project: string
  tab: Extract<ProjectTab, { kind: "browser" }>
  active: boolean
  onFavicon: (tab: string, icon: string | null | undefined) => void
  onPage: (event: TabPageEvent) => void
  controlRef: (controls: BrowserControls | null) => void
}) {
  const dispatch = useDispatch()
  const lead = useWorkspaceSelector((root) => leadOf(root.workspace, project))
  const source = useCloudBrowserSource(lead ?? null)
  const moved = useCallback(
    (location: BrowserLocation | null) => {
      if (!location?.url) {
        onFavicon(tab.id, undefined)
        if (location && location.url === "")
          dispatch(
            issuesActions.browserMoved({
              project,
              tab: tab.id,
              url: "",
              title: null,
            }),
          )
        return
      }
      onFavicon(tab.id, location.parked ? undefined : location.favicon)
      onPage({
        kind: "moved",
        tab: tab.id,
        url: location.url,
        audible: location.audible === true,
      })
      dispatch(
        issuesActions.browserMoved({
          project,
          tab: tab.id,
          url: location.url,
          title: location.title || hostOf(location.url),
        }),
      )
    },
    [dispatch, onFavicon, onPage, project, tab.id],
  )
  const gone = useCallback(() => onPage({ kind: "gone", tab: tab.id }), [onPage, tab.id])
  const pictured = useCallback(
    (picture: BrowserPicture) => onPage({ kind: "pictured", tab: tab.id, picture }),
    [onPage, tab.id],
  )
  useLayoutEffect(
    () => () => {
      onFavicon(tab.id, undefined)
      onPage({ kind: "gone", tab: tab.id })
    },
    [onFavicon, onPage, tab.id],
  )
  return (
    <BrowserView
      className="project-browser"
      active={active}
      forwardSource={source}
      initialUrl={tab.url}
      onLocationChange={moved}
      onPicture={pictured}
      onPageGone={gone}
      controlRef={controlRef}
      tabId={tab.id}
      privateTab={tab.private === true}
      onOpenTab={(url, priv) =>
        dispatch(issuesActions.browserOpened({ project, url, private: priv === true }))
      }
      onPrivateChange={(priv) =>
        dispatch(issuesActions.browserPrivacy({ project, tab: tab.id, private: priv }))
      }
      onOpenHistory={() => dispatch(issuesActions.historyOpened({ project }))}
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
  favicons,
  pages,
  prepareFront,
  closeChord,
}: {
  project: string
  tabs: readonly ProjectTab[]
  front: string
  favicons: ReadonlyMap<string, string | null>
  pages: TabPages
  prepareFront: () => void
  closeChord: string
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
  const choose = (tab: string) => dispatch(selectTab(project, tab))
  const list = useRef<HTMLDivElement>(null)
  const strip = useRef<HTMLDivElement>(null)
  const [held, setHeld] = useState<number | null>(null)
  if (tabs.length <= 1 && held !== null) setHeld(null)
  const width = useTabWidth(strip, tabs.length + 1, held)
  const [mounted] = useState(() => new Set(tabs.map((tab) => tab.id)))
  const [card, step] = useReducer(stepCard, noCard)
  useEffect(() => step({ kind: "select" }), [front])
  const open = new Set(tabs.map((tab) => tab.id))
  for (const tab of card.kind === "idle" ? [] : [card.tab])
    if (!open.has(tab)) step({ kind: "gone", tab })
  useEffect(() => {
    if (card.kind === "wait") {
      const tab = card.tab
      const timer = setTimeout(() => step({ kind: "elapse", tab }), tabCard.delayMs)
      return () => clearTimeout(timer)
    }
    if (card.kind === "idle" && card.warm) {
      const timer = setTimeout(() => step({ kind: "cool" }), tabCard.warmMs)
      return () => clearTimeout(timer)
    }
  }, [card])
  const frontIsBrowser = tabs.some((tab) => tab.id === front && tab.kind === "browser")
  const hover = (tab: string) => {
    if (card.kind === "idle" && frontIsBrowser) prepareFront()
    step({ kind: "enter", tab, front })
  }
  const carded = shownTab(card, front, open)
  const [instant, setInstant] = useState(false)
  const shownBefore = useRef<string | null>(null)
  if (shownBefore.current !== carded) {
    if (carded) setInstant(shownBefore.current !== null || card.warm)
    shownBefore.current = carded
  }
  const shut = (tab: string) => {
    const held = list.current?.contains(document.activeElement) ?? false
    setHeld(
      heldAfterClose({
        drawn: width,
        count: tabs.length + 1,
        last: tabs.at(-1)?.id === tab,
      }),
    )
    dispatch(closeTab(project, tab))
    if (held)
      requestAnimationFrame(() =>
        list.current
          ?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
          ?.focus(),
      )
  }
  return (
    <ProjectTabList
      strip={strip}
      list={list}
      name={name}
      ids={[leadTab, ...tabs.map((tab) => tab.id)]}
      front={front}
      width={width}
      onChoose={choose}
      after={
        <>
          <button
            type="button"
            className="project-tabs-add"
            aria-label="New tab"
            aria-keyshortcuts={shortcutOf(pageKeys, "newTab")}
            {...tooltip("New tab", { shortcut: chordLabel(pageKeys[0].chord, isMac) })}
            onClick={() => dispatch(issuesActions.newTabAdded({ project }))}
          >
            <DesktopIcon name="add" />
          </button>
          <span className="project-tabs-space" data-tauri-drag-region />
          {carded ? (
            <BrowserTabCard
              project={project}
              tab={tabs.find((tab) => tab.id === carded)}
              favicon={favicons.get(carded)}
              page={pages.get(carded)}
              strip={strip}
              instant={instant}
            />
          ) : null}
        </>
      }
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
          favicon={favicons.get(tab.id)}
          fresh={tab.kind === "new" && !mounted.has(tab.id)}
          selected={tab.id === front}
          audible={pages.get(tab.id)?.audible === true}
          described={carded === tab.id}
          onSelect={choose}
          onClose={shut}
          closeChord={closeChord}
          onHover={tab.kind === "browser" ? hover : undefined}
          onUnhover={tab.kind === "browser" ? () => step({ kind: "leave" }) : undefined}
        />
      ))}
    </ProjectTabList>
  )
}

export function useTabWidth(
  strip: RefObject<HTMLDivElement | null>,
  count: number,
  held: number | null = null,
): number {
  return shownWidth(fitWidth(useRoom(strip), count), held)
}

export function ProjectTabList({
  strip,
  list,
  name,
  ids,
  front,
  width,
  onChoose,
  before,
  after,
  children,
}: {
  strip: RefObject<HTMLDivElement | null>
  list: RefObject<HTMLDivElement | null>
  name: string
  ids: readonly string[]
  front: string
  width: number
  onChoose: (tab: string) => void
  before?: ReactNode
  after?: ReactNode
  children: ReactNode
}) {
  useLayoutEffect(() => {
    list.current
      ?.querySelector<HTMLElement>('[role="tab"][aria-selected="true"]')
      ?.scrollIntoView({ block: "nearest", inline: "nearest" })
  }, [list, front, ids.length])
  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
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
    const tabs = event.currentTarget
    onChoose(next)
    requestAnimationFrame(() =>
      tabs.querySelector<HTMLElement>(`[data-tab="${CSS.escape(next)}"]`)?.focus(),
    )
  }
  return (
    <div ref={strip} className="project-tabs">
      {before}
      <div
        ref={list}
        className="project-tabs-list"
        style={{ "--project-tab-width": `${width}px` } as CSSProperties}
        role="tablist"
        aria-label={name}
        onKeyDown={onKeyDown}
      >
        {children}
      </div>
      {after}
    </div>
  )
}

function reserved(child: HTMLElement): number {
  if (child.classList.contains("project-tabs-space"))
    return parseFloat(getComputedStyle(child).minWidth) || 0
  return child.offsetWidth
}

function useRoom(strip: RefObject<HTMLDivElement | null>): number {
  const [room, setRoom] = useState<number>(tabWidth.widest * 4)
  useLayoutEffect(() => {
    const node = strip.current
    if (!node) return
    const measure = () => {
      const style = getComputedStyle(node)
      const taken = [...node.children]
        .filter((child) => !child.classList.contains("project-tabs-list"))
        .reduce((sum, child) => sum + reserved(child as HTMLElement), 0)
      setRoom(
        node.clientWidth -
          parseFloat(style.paddingLeft) -
          parseFloat(style.paddingRight) -
          taken -
          parseFloat(style.columnGap || "0") * 2 -
          tabWidth.spare,
      )
    }
    measure()
    const watch = new ResizeObserver(measure)
    watch.observe(node)
    return () => watch.disconnect()
  }, [strip])
  return room
}

function ProjectTabButton({
  project,
  tab,
  favicon,
  fresh,
  selected,
  audible,
  described,
  onSelect,
  onClose,
  closeChord,
  onHover,
  onUnhover,
}: {
  project: string
  tab: ProjectTab
  favicon: string | null | undefined
  fresh: boolean
  selected: boolean
  audible: boolean
  described: boolean
  onSelect: (id: string) => void
  onClose: (id: string) => void
  closeChord: string
  onHover?: (id: string) => void
  onUnhover?: () => void
}) {
  const label = useTabLabel(project, tab, favicon)
  const agent = useSyncExternalStore(
    subscribeAgentTabs,
    () => tab.kind === "browser" && agentTabActive(tab.id),
    () => false,
  )
  return (
    <TabButton
      project={project}
      id={tab.id}
      selected={selected}
      fresh={fresh}
      label={label.text}
      icon={label.icon}
      agent={agent}
      privateTab={tab.kind === "browser" && tab.private === true}
      audible={audible}
      described={described}
      onSelect={onSelect}
      onClose={onClose}
      closeChord={selected ? closeChord : undefined}
      onHover={onHover}
      onUnhover={onUnhover}
    />
  )
}

function cardId(project: string, tab: string): string {
  return `${tabId(project, tab)}-card`
}

function BrowserTabCard({
  project,
  tab,
  favicon,
  page,
  strip,
  instant,
}: {
  project: string
  tab: ProjectTab | undefined
  favicon: string | null | undefined
  page: TabPage | undefined
  strip: RefObject<HTMLDivElement | null>
  instant: boolean
}) {
  const card = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<{ left: number; top: number } | null>(null)
  const id = tab?.id ?? ""
  useLayoutEffect(() => {
    const anchor = strip.current?.querySelector<HTMLElement>(
      `[data-tab="${CSS.escape(id)}"]`,
    )
    if (!anchor || !card.current) return
    const at = anchor.getBoundingClientRect()
    const width = card.current.offsetWidth
    setPlace({
      left: Math.max(8, Math.min(at.left, innerWidth - width - 8)),
      top: at.bottom + 6,
    })
  }, [id, strip])
  useBrowserOverlay(place !== null, place ? `${place.left},${place.top}` : "")
  if (tab?.kind !== "browser") return null
  const host = hostOf(tab.url) ?? tab.url
  const picture =
    page?.picture && page.picture.url === tab.url ? page.picture.image : null
  const icon =
    favicon !== undefined
      ? favicon
      : URL.canParse(tab.url)
        ? browserFavicons.peek(tab.url)
        : null
  return (
    <PopoverSurface
      ref={card}
      id={cardId(project, tab.id)}
      role="tooltip"
      data-browser-card=""
      data-instant={instant || undefined}
      className="project-tab-card"
      style={
        place
          ? { left: place.left, top: place.top }
          : { left: 0, top: 0, visibility: "hidden" }
      }
    >
      <div className="project-tab-card-text">
        <p className="project-tab-card-title">{tab.title ?? host}</p>
        <p className="project-tab-card-host">
          {icon ? (
            <img alt="" className="browser-tab-favicon" src={icon} draggable={false} />
          ) : (
            <DesktopIcon name="site" />
          )}
          <span>{host}</span>
          {page?.audible ? (
            <DesktopIcon
              name="speaker"
              className="project-tab-card-sound"
              aria-label="Playing sound"
            />
          ) : null}
        </p>
      </div>
      {picture ? (
        <img
          alt=""
          className="project-tab-card-picture"
          src={picture}
          draggable={false}
        />
      ) : null}
    </PopoverSurface>
  )
}

export function placeTabLabel(kind: "tasks" | "chats" | "artifacts"): {
  text: string
  icon: ReactNode
} {
  if (kind === "artifacts")
    return { text: "Artifacts", icon: <DesktopIcon name="library" /> }
  return kind === "tasks"
    ? { text: "Tasks", icon: <PlaceGlyph name="issues" /> }
    : { text: "Chats", icon: <DesktopIcon name="search" /> }
}

function useTabLabel(
  project: string,
  tab: ProjectTab,
  favicon: string | null | undefined,
): { text: string; icon: ReactNode } {
  const copy = useIssuesSelector((root) => selectProjectCopy(root, project))
  const session = useWorkspaceSelector((root) =>
    tab.kind === "chat" && Object.hasOwn(root.workspace.sessions, tab.sessionId)
      ? root.workspace.sessions[tab.sessionId]
      : undefined,
  )
  const terminal = useWorkspaceSelector((root) =>
    tab.kind === "terminal" && Object.hasOwn(root.workspace.terminals, tab.terminalId)
      ? root.workspace.terminals[tab.terminalId]
      : undefined,
  )
  if (tab.kind === "tasks" || tab.kind === "chats" || tab.kind === "artifacts")
    return placeTabLabel(tab.kind)
  if (tab.kind === "new") return { text: "New tab", icon: <DesktopIcon name="newTab" /> }
  if (tab.kind === "history")
    return { text: "History", icon: <DesktopIcon name="history" /> }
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
  if (tab.kind === "terminal") {
    const text = terminal?.title.trim() ? terminal.title : "Terminal"
    return {
      text,
      icon: <TerminalIcon agent={terminalAgentOf(terminal)} size={18} />,
    }
  }
  const icon =
    favicon !== undefined
      ? favicon
      : URL.canParse(tab.url)
        ? browserFavicons.peek(tab.url)
        : null
  return {
    text: tab.title ?? (tab.url ? (hostOf(tab.url) ?? tab.url) : "Browser"),
    icon: icon ? (
      <img alt="" className="browser-tab-favicon" src={icon} draggable={false} />
    ) : (
      <DesktopIcon name="site" />
    ),
  }
}

export function TabButton({
  project,
  id,
  selected,
  fresh = false,
  label,
  icon,
  audible = false,
  described = false,
  agent = false,
  privateTab = false,
  onSelect,
  onClose,
  closeChord,
  onHover,
  onUnhover,
}: {
  project: string
  id: string
  selected: boolean
  fresh?: boolean
  label: string
  icon: ReactNode
  audible?: boolean
  described?: boolean
  agent?: boolean
  privateTab?: boolean
  onSelect: (id: string) => void
  onClose?: (id: string) => void
  closeChord?: string
  onHover?: (id: string) => void
  onUnhover?: () => void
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
      data-fresh={fresh || undefined}
      data-audible={audible || undefined}
      data-agent={agent ? "active" : undefined}
      data-private={privateTab || undefined}
      title={onHover ? undefined : label}
      aria-describedby={described ? cardId(project, id) : undefined}
      onPointerEnter={onHover ? () => onHover(id) : undefined}
      onPointerLeave={onUnhover}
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
      {audible ? (
        <DesktopIcon
          name="speaker"
          className="project-tab-sound"
          aria-label="Playing sound"
        />
      ) : null}
      {onClose ? (
        <button
          type="button"
          className="project-tab-close"
          aria-label={`Close ${label}`}
          {...(closeChord ? tooltip("Close tab", { shortcut: closeChord }) : {})}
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
