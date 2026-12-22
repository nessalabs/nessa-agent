import {
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react"
import { ArrowLeft, RotateCw, X } from "lucide-react"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import { ContextMenu, ContextMenuContent, ContextMenuTrigger, MenuItem } from "../ui/menu"
import { DesktopIcon } from "../ui/icons"
import { IconButton } from "../ui/icon-button"
import { holdSession } from "../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../workspace/adapters/store/hooks"
import { selectSession, selectTranscript } from "../workspace/adapters/store/selectors"
import { freshSessionId, untitledIds } from "./sample-ids"
import {
  firstArtifactChoices,
  type ArtifactChoices,
} from "../workspace/model/chat-details"
import { ArtifactGlyph } from "../workspace/ui/artifacts/artifact-glyph"
import { Conversation } from "../workspace/ui/panes/conversation"
import { useSidebarView } from "../workspace/ui/chrome/sidebar-view"
import {
  mockState,
  setMock,
  useMock,
  type ArtifactTab,
  type NewTab,
  type OpenTab,
  type WebTab,
} from "./model"
import { sintra } from "./own-tabs"
import "../issues/ui/new-tab.css"
import "./artifact-tabs.css"

const ArtifactDocument = lazy(async () => ({
  default: (await import("../workspace/ui/artifacts/artifact-document")).ArtifactDocument,
}))

const ignoreHeading = () => {}

const isArtifact = (tab: OpenTab | undefined): tab is ArtifactTab =>
  tab !== undefined && "sessionId" in tab

export function openTab(tab: OpenTab) {
  const { tabs, front, beside } = mockState()
  const at = tabs.find((each) => each.id === front)
  const open = tabs.some((each) => each.id === tab.id)
  const rest = at?.kind === "new" && open ? tabs.filter((each) => each !== at) : tabs
  setMock({
    folder: null,
    page: null,
    tabs: open
      ? rest
      : at?.kind === "new"
        ? tabs.map((each) => (each === at ? tab : each))
        : [...tabs, tab],
    front: tab.id,
    beside: tab.id === beside ? front : beside,
  })
}

function openNew() {
  const { tabs, opened } = mockState()
  const id = `new-${opened}`
  setMock({
    opened: opened + 1,
    tabs: [...tabs, { id, kind: "new", title: "New tab", picking: false }],
    front: id,
    tabChat: false,
  })
}

function openWeb() {
  const { opened } = mockState()
  setMock({ opened: opened + 1 })
  openTab({ id: `web-${opened}`, kind: "web", title: "New page", page: "" })
}

export function openBlank(): string | undefined {
  const { made, folders, folder } = mockState()
  const id = untitledIds.find((each) => !made.includes(each))
  if (id === undefined) return
  setMock({
    made: [...made, id],
    folders: folders.map((each) =>
      each.id === folder ? { ...each, holds: [...each.holds, id] } : each,
    ),
  })
  openTab({ id, kind: "document", title: "Untitled", sessionId: freshSessionId })
  return id
}

function ChatPanelGlyph() {
  return (
    <svg viewBox="0 0 20 20" fill="none" aria-hidden="true">
      <rect
        x="3"
        y="4"
        width="14"
        height="12"
        rx="2.5"
        stroke="currentColor"
        strokeWidth="1.4"
      />
      <path d="M12 4.5v11" stroke="currentColor" strokeWidth="1.4" />
    </svg>
  )
}

function closeTab(id: string) {
  const { tabs, front, beside } = mockState()
  const at = tabs.findIndex((each) => each.id === id)
  const left = tabs.filter((each) => each.id !== id)
  const next = left[Math.min(at, left.length - 1)]?.id ?? null
  const now = front === id ? (beside ?? next) : front
  setMock({
    tabs: left,
    front: now,
    beside: beside === id || beside === now ? null : beside,
  })
}

function choose(id: string) {
  const { front, beside } = mockState()
  setMock({ front: id, beside: id === beside ? front : beside })
}

function TabGlyph({ tab }: { tab: OpenTab }) {
  return tab.kind === "web" || tab.kind === "new" ? (
    <DesktopIcon name={tab.kind === "web" ? "site" : "add"} />
  ) : (
    <ArtifactGlyph kind={tab.kind} />
  )
}

export function ArtifactTabs({ library }: { library: ReactNode }) {
  const tabs = useMock((state) => state.tabs)
  const front = useMock((state) => state.front)
  const beside = useMock((state) => state.beside)
  const chat = useMock((state) => state.tabChat)
  const shown = tabs.find((each) => each.id === front)
  const other = tabs.find((each) => each.id === beside)
  const about = [shown, other].find(isArtifact)
  return (
    <div className="pm-space">
      <div className="project-tabs pm-space-tabs">
        <div className="project-tabs-list" role="tablist" aria-label="Open artifacts">
          {tabs.map((tab) => (
            <ContextMenu key={tab.id}>
              <ContextMenuTrigger asChild>
                <div
                  role="tab"
                  tabIndex={tab.id === front ? 0 : -1}
                  className="project-tab"
                  aria-selected={tab.id === front}
                  data-beside={tab.id === beside || undefined}
                  onClick={() => choose(tab.id)}
                  onKeyDown={(event) => {
                    if (event.key === "Enter" || event.key === " ") choose(tab.id)
                  }}
                >
                  <span className="project-tab-icon">
                    <TabGlyph tab={tab} />
                  </span>
                  <span className="project-tab-label">{tab.title}</span>
                  <button
                    type="button"
                    className="project-tab-close"
                    aria-label={`Close ${tab.title}`}
                    onClick={(event) => {
                      event.stopPropagation()
                      closeTab(tab.id)
                    }}
                  >
                    <DesktopIcon name="close" size={10} />
                  </button>
                </div>
              </ContextMenuTrigger>
              <ContextMenuContent>
                {tab.id === front ? null : (
                  <MenuItem
                    onSelect={() =>
                      setMock(
                        tab.id === beside
                          ? { beside: null }
                          : { beside: tab.id, tabChat: false },
                      )
                    }
                  >
                    {tab.id === beside ? "Stop showing beside" : "Show beside"}
                  </MenuItem>
                )}
                <MenuItem onSelect={() => closeTab(tab.id)}>Close tab</MenuItem>
              </ContextMenuContent>
            </ContextMenu>
          ))}
        </div>
        <IconButton icon="add" label="New tab" className="pm-tab-add" onClick={openNew} />
        <span className="project-tabs-space" />
        {about ? (
          <IconButton
            icon={<ChatPanelGlyph />}
            label={chat ? "Hide chat" : "Show chat"}
            className="pm-chat-toggle"
            data-shown={chat || undefined}
            aria-expanded={chat}
            onClick={() =>
              setMock(
                chat
                  ? { tabChat: false }
                  : { tabChat: true, front: about.id, beside: null },
              )
            }
          />
        ) : null}
      </div>
      <div className="pm-tab-panes">
        {tabs
          .filter((tab) => tab === shown || tab === other)
          .map((tab) => (
            <section key={tab.id} className="pm-tab-pane" aria-label={tab.title}>
              {isArtifact(tab) ? (
                <ArtifactPane tab={tab} />
              ) : tab.kind === "web" ? (
                <WebPane tab={tab} />
              ) : tab.picking ? (
                <div className="pm-tab-library">{library}</div>
              ) : (
                <NewTabPane tab={tab} />
              )}
            </section>
          ))}
        {chat && about ? <TabChat tab={about} /> : null}
      </div>
    </div>
  )
}

function NewTabPane({ tab }: { tab: NewTab }) {
  const pick = () =>
    setMock({
      tabs: mockState().tabs.map((each) =>
        each.id === tab.id ? { ...tab, title: "Artifacts", picking: true } : each,
      ),
    })
  return (
    <div className="pm-new-tab">
      <button type="button" className="project-new-tab-tile" onClick={pick}>
        <span className="project-new-tab-tile-icon">
          <DesktopIcon name="library" />
        </span>
        <span className="project-new-tab-tile-label">Artifacts</span>
      </button>
      <button type="button" className="project-new-tab-tile" onClick={openWeb}>
        <span className="project-new-tab-tile-icon">
          <DesktopIcon name="site" />
        </span>
        <span className="project-new-tab-tile-label">Web browser</span>
      </button>
    </div>
  )
}

function ArtifactPane({ tab }: { tab: ArtifactTab }) {
  const dispatch = useWorkspaceDispatch()
  const editing = useMock((state) => state.tabEditing) || tab.sessionId === freshSessionId
  const [choices, setChoices] = useState<ArtifactChoices>({
    ...firstArtifactChoices,
    mode: editing && tab.kind === "document" ? "editing" : "viewing",
  })
  useEffect(() => {
    void dispatch(holdSession({ sessionId: tab.sessionId }))
  }, [dispatch, tab.sessionId])
  const published = useWorkspaceSelector(
    (state) => selectTranscript(state, tab.sessionId)?.published,
  )
  const file = useMemo(
    () => published?.find((part) => part.artifactId === tab.id),
    [published, tab.id],
  )
  const onChoices = useCallback(
    (next: Partial<ArtifactChoices>) => setChoices((now) => ({ ...now, ...next })),
    [],
  )
  return (
    <Suspense fallback={null}>
      <ArtifactDocument
        sessionId={tab.sessionId}
        artifactId={tab.id}
        file={file}
        choices={choices}
        onChoices={onChoices}
      >
        {({ kind, actions, body, note }) => (
          <div
            className="artifact-view pm-tab-artifact"
            data-artifact-width={kind === "document" ? "standard" : undefined}
          >
            <div className="pm-tab-bar">
              {note}
              <span className="artifact-toolbar-spacer" />
              {actions}
            </div>
            <div data-slot="focus-view-body" className="pm-tab-body">
              {body}
            </div>
          </div>
        )}
      </ArtifactDocument>
    </Suspense>
  )
}

function TabChat({ tab }: { tab: ArtifactTab }) {
  const gone = useMock((state) => state.chatGone)
  const from = useWorkspaceSelector((state) => selectSession(state, tab.sessionId)?.title)
  const blank = tab.sessionId === freshSessionId
  const sessionId = gone ? freshSessionId : tab.sessionId
  return (
    <aside
      className="pm-tab-chat"
      data-fresh={gone || blank || undefined}
      aria-label="Chat"
    >
      <header>
        {gone || blank ? (
          <strong>New chat</strong>
        ) : (
          <span>
            From <strong>{from ?? "Chat"}</strong>
          </span>
        )}
        <button
          type="button"
          className="settings-titlebar-button"
          aria-label="Close chat"
          onClick={() => setMock({ tabChat: false })}
        >
          <X aria-hidden="true" />
        </button>
      </header>
      {gone && !blank ? (
        <p className="pm-tab-chat-about">
          <ArtifactGlyph kind={tab.kind} />
          <span>
            {tab.title}
            <small>Its first chat was deleted. This one can edit it too.</small>
          </span>
        </p>
      ) : null}
      <div className="chat-views-side-chat">
        <Conversation
          key={sessionId}
          sessionId={sessionId}
          onHeadingVisible={ignoreHeading}
        />
      </div>
    </aside>
  )
}

function WebPane({ tab }: { tab: WebTab }) {
  const [typed, setTyped] = useState(tab.page)
  const go = (page: string) => {
    const title = page === "" ? "New page" : "Sintra in a day"
    setTyped(page)
    setMock({
      tabs: mockState().tabs.map((each) =>
        each.id === tab.id ? { ...tab, page, title } : each,
      ),
    })
  }
  return (
    <div className="pm-web-pane">
      <form
        className="pm-tab-bar"
        onSubmit={(event) => {
          event.preventDefault()
          if (typed.trim()) go(sintra)
        }}
      >
        <button
          type="button"
          className="settings-titlebar-button"
          aria-label="Back"
          disabled={tab.page === ""}
          onClick={() => go("")}
        >
          <ArrowLeft aria-hidden="true" />
        </button>
        <button
          type="button"
          className="settings-titlebar-button"
          aria-label="Reload"
          disabled={tab.page === ""}
        >
          <RotateCw aria-hidden="true" />
        </button>
        <input
          aria-label="Address"
          placeholder="Search or type an address"
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
        />
      </form>
      {tab.page === "" ? <div className="pm-web-empty" /> : <SintraPage />}
    </div>
  )
}

const visits: readonly (readonly [string, string])[] = [
  [
    "Pena Palace",
    "Book the 9:30 entry. By eleven the queue for the bus is an hour long.",
  ],
  ["Quinta da Regaleira", "Ten minutes on foot from the old town. Allow two hours."],
  ["Moorish Castle", "The best view, and the quietest of the three after four o’clock."],
]

function SintraPage(): ReactNode {
  return (
    <article className="pm-web-page">
      <h1>Sintra in a day</h1>
      <p>
        Trains leave Rossio station about every half hour and take forty minutes. Go on a
        weekday if you can.
      </p>
      {visits.map(([name, words]) => (
        <section key={name}>
          <h2>{name}</h2>
          <p>{words}</p>
        </section>
      ))}
    </article>
  )
}

export function OpenTabsRow() {
  const tabs = useMock((state) => state.tabs)
  const front = useMock((state) => state.front)
  const sidebar = useSidebarView()
  const tab = tabs.find((each) => each.id === front) ?? tabs[0]
  if (!tab) return null
  const inLibrary = sidebar?.state.view === "library"
  return (
    <SidebarMenuItem
      size="xs"
      className="issues-side-row"
      data-row=""
      aria-current={(inLibrary && front !== null) || undefined}
      isActive={inLibrary && front !== null}
      icon={
        <span className="issues-side-slot">
          <TabGlyph tab={tab} />
        </span>
      }
      trailing={
        <span className="issues-side-space-end">
          {tabs.length > 1 ? (
            <span className="issues-side-space-count" aria-label={`${tabs.length} tabs`}>
              {tabs.length}
            </span>
          ) : null}
          <IconButton
            icon="close"
            label="Close"
            tone="faint"
            onClick={() => setMock({ tabs: [], front: null, beside: null })}
          />
        </span>
      }
      onClick={() => {
        setMock({ front: tab.id })
        sidebar?.dispatch({ type: "showLibrary" })
      }}
    >
      {tab.title}
    </SidebarMenuItem>
  )
}
