import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react"
import { ArrowLeft, Columns2, MessageCircle, RotateCw, X } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { SidebarMenuItem } from "@nessa-ui/react/sidebar"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../ui/menu"
import { DesktopIcon } from "../ui/icons"
import { IconButton } from "../ui/icon-button"
import { openSession } from "../workspace/adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../workspace/adapters/store/hooks"
import { selectSession, selectTranscript } from "../workspace/adapters/store/selectors"
import { freshSessionId } from "../workspace/adapters/in-memory/sample-pages"
import {
  firstArtifactChoices,
  type ArtifactChoices,
} from "../workspace/model/chat-details"
import { ArtifactDocument } from "../workspace/ui/artifacts/artifact-document"
import { ArtifactGlyph } from "../workspace/ui/artifacts/artifact-glyph"
import { Conversation } from "../workspace/ui/panes/conversation"
import { useSidebarView } from "../workspace/ui/chrome/sidebar-view"
import {
  mockState,
  setMock,
  useMock,
  type ArtifactTab,
  type OpenTab,
  type WebTab,
} from "./model"
import { notesTab, sintra, tripTab } from "./own-tabs"
import "./artifact-tabs.css"

const ignoreHeading = () => {}

const isArtifact = (tab: OpenTab | undefined): tab is ArtifactTab =>
  tab !== undefined && "sessionId" in tab

export function openTab(tab: OpenTab) {
  const { tabs, front, beside } = mockState()
  setMock({
    tabs: tabs.some((each) => each.id === tab.id) ? tabs : [...tabs, tab],
    front: tab.id,
    beside: tab.id === beside ? front : beside,
  })
}

function openWeb() {
  const taken = mockState().tabs.length + 1
  openTab({ id: `web-${taken}-${Date.now()}`, kind: "web", title: "New page", page: "" })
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
  return tab.kind === "web" ? (
    <DesktopIcon name="site" />
  ) : (
    <ArtifactGlyph kind={tab.kind} />
  )
}

export function ArtifactTabs() {
  const tabs = useMock((state) => state.tabs)
  const front = useMock((state) => state.front)
  const beside = useMock((state) => state.beside)
  const chat = useMock((state) => state.tabChat)
  const shown = tabs.find((each) => each.id === front)
  const other = tabs.find((each) => each.id === beside)
  const about = [shown, other].find(isArtifact)
  const next = tabs.find((each) => each.id !== front)
  return (
    <div className="pm-space">
      <div className="project-tabs pm-space-tabs">
        <div className="project-tabs-list" role="tablist" aria-label="Open artifacts">
          {tabs.map((tab) => (
            <div
              key={tab.id}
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
          ))}
        </div>
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <button type="button" className="pm-tab-add" aria-label="Open a tab">
              <DesktopIcon name="add" size={14} />
            </button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="start">
            <MenuItem onSelect={openWeb}>
              <DesktopIcon name="site" />
              Web page
            </MenuItem>
            <MenuSeparator />
            {[tripTab, notesTab].map((tab) => (
              <MenuItem key={tab.id} onSelect={() => openTab(tab)}>
                <ArtifactGlyph kind={tab.kind} />
                {tab.title}
              </MenuItem>
            ))}
            <MenuItem onSelect={() => setMock({ front: null })}>
              <DesktopIcon name="library" />
              All artifacts
            </MenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
        <span className="project-tabs-space" />
        {next ? (
          <IconButton
            icon={<Columns2 />}
            label={other ? "Show one tab" : "Side by side"}
            aria-pressed={other !== undefined}
            onClick={() => setMock({ beside: other ? null : next.id, tabChat: false })}
          />
        ) : null}
        {about ? (
          <Button
            variant="ghost"
            size="28"
            className="pm-chat-toggle"
            aria-expanded={chat}
            onClick={() =>
              setMock(
                chat
                  ? { tabChat: false }
                  : { tabChat: true, front: about.id, beside: null },
              )
            }
          >
            <MessageCircle />
            {chat ? "Hide chat" : "Show chat"}
          </Button>
        ) : null}
      </div>
      <div className="pm-tab-panes">
        {tabs
          .filter((tab) => tab === shown || tab === other)
          .map((tab) => (
            <section key={tab.id} className="pm-tab-pane" aria-label={tab.title}>
              {isArtifact(tab) ? <ArtifactPane tab={tab} /> : <WebPane tab={tab} />}
            </section>
          ))}
        {chat && about ? <TabChat tab={about} /> : null}
      </div>
    </div>
  )
}

function ArtifactPane({ tab }: { tab: ArtifactTab }) {
  const dispatch = useWorkspaceDispatch()
  const editing = useMock((state) => state.tabEditing)
  const [choices, setChoices] = useState<ArtifactChoices>({
    ...firstArtifactChoices,
    mode: editing && tab.kind === "document" ? "editing" : "viewing",
  })
  useEffect(() => {
    void dispatch(openSession({ sessionId: tab.sessionId }))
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
  )
}

function TabChat({ tab }: { tab: ArtifactTab }) {
  const gone = useMock((state) => state.chatGone)
  const from = useWorkspaceSelector((state) => selectSession(state, tab.sessionId)?.title)
  const sessionId = gone ? freshSessionId : tab.sessionId
  return (
    <aside className="pm-tab-chat" aria-label="Chat">
      <header>
        {gone ? (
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
      {gone ? (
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
