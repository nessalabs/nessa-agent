import { artifactBounds } from "@nessa/client"
import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import { storedPreference } from "../../adapters/stored-preference"
import { pagesMockOn } from "../../pages-mock/flag"
import { ArtifactTabs, openTab } from "../../pages-mock/artifact-tabs"
import {
  LibraryAdd,
  LibraryMenu,
  newFolder,
  OwnFolders,
  useOwnFolder,
} from "../../pages-mock/library-folders"
import { PageSettings } from "../../pages-mock/page-settings"
import { mockState, setMock, useMock, type LibraryTab } from "../../pages-mock/model"
import { MockLibraryNotice } from "../../pages-mock/window-parts"
import { DesktopIcon } from "../../ui/icons"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { openArtifact, openSession } from "../../workspace/adapters/store/commands"
import {
  selectChannels,
  selectReadableGateways,
} from "../../workspace/adapters/store/selectors"
import { artifactTitleOf } from "../../workspace/model/artifacts"
import { everything, type LibraryQuestion } from "../model/library-ask"
import { sessionOf, type LibraryRow } from "../model/library-row"
import {
  LibraryFilters,
  LibraryResults,
  type LibraryLayout,
  type RowActions,
} from "./library-gallery"
import { useLibraryFeed } from "./use-library-feed"
import "./library.css"

export const layoutPreference = storedPreference<LibraryLayout>({
  key: "nessa.desktop.library-layout",
  event: "nessa:library-layout",
  parse: (stored) => (stored === "list" ? "list" : "grid"),
  serialize: (layout) => layout,
})

const libraryTabs: Readonly<Record<LibraryTab, string>> = {
  recents: "Recents",
  artifacts: "Artifacts",
  projects: "Projects",
}

const tabsShown = Object.keys(libraryTabs) as LibraryTab[]

function tabOf(value: unknown): LibraryTab {
  return value === "artifacts" || value === "projects" ? value : "recents"
}

export function useTypedQuery(
  question: LibraryQuestion,
  onQuestion: (question: LibraryQuestion) => void,
): readonly [string, (typed: string) => void] {
  const [typed, setTyped] = useState(question.query)
  useEffect(() => {
    if (typed === question.query) return
    const wait = setTimeout(() => onQuestion({ ...question, query: typed }), 180)
    return () => clearTimeout(wait)
  }, [typed, question, onQuestion])
  return [typed, setTyped]
}

export function useRowActions(refresh: () => void, leave: () => void): RowActions {
  const dispatch = useWorkspaceDispatch()
  return useMemo(
    () => ({
      open: (row: LibraryRow) => {
        if (pagesMockOn && mockState().browser === null) {
          openTab({
            id: row.artifactId,
            kind:
              row.kind === "document" || row.kind === "page" || row.kind === "dashboard"
                ? row.kind
                : "file",
            title: artifactTitleOf(row.name),
            sessionId: sessionOf(row),
          })
          return
        }
        if (mockState().browser !== null) {
          setMock({ browser: "sample", sample: artifactTitleOf(row.name) })
          return
        }
        dispatch(openArtifact({ sessionId: sessionOf(row), artifactId: row.artifactId }))
        leave()
      },
      goToChat: (row: LibraryRow) => {
        dispatch(openSession({ sessionId: sessionOf(row) }))
        leave()
      },
      deleted: refresh,
    }),
    [dispatch, refresh, leave],
  )
}

export function LibraryPage() {
  const page = useMock((state) => state.page)
  return page === null ? <LibraryList /> : <PageSettings id={page} />
}

function LibraryList() {
  const gateways = useWorkspaceSelector(selectReadableGateways)
  const sidebar = useSidebarView()
  const channels = useWorkspaceSelector(selectChannels)
  const tab = useMock((state) => state.libraryTab)
  const setTab = (next: LibraryTab) => setMock({ libraryTab: next })
  const [folder, setFolder] = useState<string | null>(null)
  const [question, setQuestion] = useState<LibraryQuestion>(everything)
  const [layout, setLayout] = layoutPreference.usePreference()
  const scoped: LibraryQuestion = useMemo(
    () => ({
      ...question,
      sort: tab === "recents" ? "recent" : "newest",
      scope: folder === null ? { kind: "all" } : { kind: "project", project: folder },
    }),
    [question, folder, tab],
  )
  const browsing = tab === "projects" && folder === null
  const { feed, wantMore, refresh } = useLibraryFeed(scoped, browsing ? [] : gateways)
  const leave = useCallback(
    () => sidebar?.dispatch({ type: "workspaceMoved" }),
    [sidebar],
  )
  const actions = useRowActions(refresh, leave)
  const [typed, setTyped] = useTypedQuery(question, setQuestion)
  const addFolder = () => {
    if (folder === null) setTab("artifacts")
    newFolder(folder ?? "")
  }
  const folderName = channels.find((channel) => channel.id === folder)?.name
  const own = useOwnFolder()
  const list = (
    <div
      className="library-page"
      data-library-page
      data-arranging={pagesMockOn || undefined}
    >
      <div className="library-head">
        {folder !== null || own ? (
          <nav className="library-crumb" aria-label="Library">
            <button
              type="button"
              className="library-crumb-back"
              onClick={() => {
                setFolder(null)
                setMock({ folder: null })
              }}
            >
              Library
            </button>
            <DesktopIcon name="chevronRight" size={14} />
            {own && folderName ? (
              <>
                <button
                  type="button"
                  className="library-crumb-back"
                  onClick={() => setMock({ folder: null })}
                >
                  {folderName}
                </button>
                <DesktopIcon name="chevronRight" size={14} />
              </>
            ) : null}
          </nav>
        ) : null}
        <h1 className="library-title">{own?.name ?? folderName ?? "Library"}</h1>
        <SearchField
          className="library-search"
          aria-label="Search artifacts"
          placeholder="Search"
          maxLength={artifactBounds.libraryQueryCharacters}
          value={typed}
          onValueChange={setTyped}
        />
        <LibraryAdd onFolder={addFolder} />
      </div>
      {folder === null && !own ? (
        <Tabs value={tab} onValueChange={(value) => setTab(tabOf(value))}>
          <TabsList aria-label="Library" className="library-tabs">
            {tabsShown.map((each) => (
              <TabsTrigger key={each} value={each} className="library-tab">
                {libraryTabs[each]}
              </TabsTrigger>
            ))}
          </TabsList>
        </Tabs>
      ) : null}
      <MockLibraryNotice />
      {browsing ? (
        <ProjectFolders
          projects={channels}
          query={question.query}
          onOpen={(project) => setFolder(project)}
        />
      ) : (
        <>
          <LibraryFilters
            feed={feed}
            question={question}
            onQuestion={setQuestion}
            layout={layout}
            onLayout={setLayout}
          />
          {own || (tab === "recents" && folder === null) ? null : (
            <OwnFolders place={folder ?? ""} query={question.query} />
          )}
          <LibraryResults
            flat={tab === "recents" && folder === null && !own}
            question={scoped}
            feed={feed}
            layout={layout}
            scoped={folder !== null}
            actions={actions}
            onMore={wantMore}
          />
        </>
      )}
    </div>
  )
  return <LibraryMenu onFolder={addFolder}>{list}</LibraryMenu>
}

function ProjectFolders({
  projects,
  query,
  onOpen,
}: {
  projects: readonly { readonly id: string; readonly name: string }[]
  query: string
  onOpen: (project: string) => void
}): ReactNode {
  const folded = query.trim().toLocaleLowerCase()
  const shown = projects.filter((project) =>
    project.name.toLocaleLowerCase().includes(folded),
  )
  if (shown.length === 0) return <p className="library-empty">Nothing matches.</p>
  return (
    <ul role="list" className="library-folders" data-library-folders>
      {shown.map((project) => (
        <li key={project.id}>
          <button
            type="button"
            className="library-folder"
            data-library-folder={project.name}
            onClick={() => onOpen(project.id)}
          >
            <span className="library-folder-thumb" aria-hidden="true">
              <span className="library-folder-back" />
              <span className="library-folder-front">
                <span data-w="60" />
                <span data-w="90" />
                <span data-w="80" />
                <span data-w="86" />
              </span>
              <span className="library-folder-mark">
                <DesktopIcon name="folder" size={18} />
              </span>
            </span>
            <span className="library-folder-name">{project.name}</span>
          </button>
        </li>
      ))}
    </ul>
  )
}

export default function LibraryPlace() {
  const reading = useMock((state) => state.front !== null)
  const scene = useMock((state) => state.scene)
  return reading ? (
    <ArtifactTabs library={<LibraryPage />} />
  ) : (
    <LibraryPage key={scene} />
  )
}
