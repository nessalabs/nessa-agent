import { artifactBounds } from "@nessa/client/internal"
import {
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useState,
  type ReactNode,
} from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import { storedPreference } from "../../adapters/stored-preference"
import { ProjectFolder } from "../../ui/folder/project-folder"
import { DesktopIcon } from "../../ui/icons"
import { useSidebarView } from "../../workspace/ui/chrome/sidebar-view"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
} from "../../workspace/adapters/store/hooks"
import { openArtifact, openSession } from "../../workspace/adapters/store/commands"
import {
  selectChannels,
  selectProjects,
  selectAwayGateways,
  selectReadableGateways,
} from "../../workspace/adapters/store/selectors"
import { useArtifactPorts } from "../../workspace/ui/artifacts/use-artifact"
import type { PageLink } from "../../publish/model/page"
import { everything, type LibraryQuestion } from "../model/library-ask"
import type { LibraryRow } from "../model/library-row"
import { useChatOfRow } from "./use-chat-of-row"
import {
  browsingProjects,
  type LibraryPlace,
  type LibraryTab,
} from "../model/library-place"
import { useCopyFromLink, useOpenCopy } from "./copy-from-link"
import { LibraryFilters, type LibraryLayout } from "./library-filters"
import {
  artifactMaking,
  FolderGrid,
  folderMaking,
  LibraryAdd,
  LibraryArea,
} from "./library-folders"
import { LibraryResults } from "./library-gallery"
import { useLibraryPlace } from "./library-provider"
import type { RowActions } from "./library-row-menu"
import { useLibraryFeed } from "./use-library-feed"
import { LibraryHost } from "../library-host"
import type { LibraryOpening } from "../open-library"
import { useLibraryShelf } from "./use-library-shelf"
import "./library.css"

export const layoutPreference = storedPreference<LibraryLayout>({
  key: "nessa.desktop.library-layout",
  parse: (stored) => (stored === "list" ? "list" : "grid"),
  serialize: (layout) => layout,
})

const libraryTabs: Readonly<Record<LibraryTab, string>> = {
  recents: "Recents",
  artifacts: "Artifacts",
  projects: "Projects",
}

const noGateways: readonly string[] = []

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

export function useRowActions(
  refresh: () => void,
  leave: () => void,
  {
    place,
    question,
    openAlone,
  }: {
    place?: Omit<LibraryPlace, "naming">
    question?: LibraryQuestion
    openAlone?: (row: LibraryRow) => void
  } = {},
): RowActions {
  const dispatch = useWorkspaceDispatch()
  const show = useSidebarView()?.dispatch
  const from = useMemo(
    (): Omit<LibraryOpening, "page"> =>
      place
        ? {
            tab: place.tab,
            where: place.where,
            project: place.project,
            folder: place.folder,
            ...(question ? { question } : {}),
          }
        : {},
    [place, question],
  )
  const { openTab } = useContext(LibraryHost)
  const chatOf = useChatOfRow()
  return useMemo(
    () => ({
      opens: (row: LibraryRow) =>
        openTab !== null || openAlone !== undefined || chatOf(row) !== undefined,
      open: (row: LibraryRow) => {
        const sessionId = chatOf(row)
        if (openTab) openTab(row)
        else if (sessionId === undefined) openAlone?.(row)
        else
          dispatch(
            openArtifact({
              sessionId,
              gatewayId: row.gatewayId,
              artifactId: row.artifactId,
            }),
          )
        leave()
      },
      goToChat: (row: LibraryRow) => {
        const sessionId = chatOf(row)
        if (sessionId === undefined) return
        dispatch(openSession({ sessionId }))
        leave()
      },
      deleted: refresh,
      ...(show
        ? {
            pageSettings: ({ pageId }: PageLink) =>
              show({
                type: "showLibrary",
                at: { page: pageId, ...from },
              }),
          }
        : {}),
    }),
    [chatOf, dispatch, openTab, openAlone, refresh, leave, show, from],
  )
}

export function LibraryPage() {
  const gateways = useWorkspaceSelector(selectReadableGateways)
  const away = useWorkspaceSelector(selectAwayGateways)
  const sidebar = useSidebarView()
  const channels = useWorkspaceSelector(selectChannels)
  const projects = useWorkspaceSelector(selectProjects)
  const { opening, openingTaken, openTab } = useContext(LibraryHost)
  const openedAt = sidebar?.state.library ?? opening
  const [question, setQuestion] = useState<LibraryQuestion>(
    openedAt?.question ?? everything,
  )
  const [typed, setTyped] = useTypedQuery(question, setQuestion)
  const ask = useCallback(
    (next: LibraryQuestion) => {
      setTyped(next.query)
      setQuestion(next)
    },
    [setTyped],
  )
  const clear = useCallback(() => ask(everything), [ask])
  const opened = useCallback(
    (at: LibraryOpening) => {
      ask(at.question ?? everything)
      openingTaken()
    },
    [ask, openingTaken],
  )
  const control = useLibraryPlace(openedAt, opened)
  const [place, go] = control
  const { tab, project, folder } = place
  const [layout, setLayout] = layoutPreference.usePreference()
  const scoped: LibraryQuestion = useMemo(
    () => ({
      ...question,
      sort: tab === "recents" ? "recent" : "newest",
      scope: project === null ? { kind: "all" } : { kind: "project", project },
      folder,
    }),
    [question, project, folder, tab],
  )
  const browsing = browsingProjects(place)
  const view = useLibraryFeed(
    scoped,
    browsing ? noGateways : gateways,
    browsing ? noGateways : away,
  )
  const { feed, wantMore, refresh } = view
  const shelf = useLibraryShelf(view, scoped, control)
  const leave = useCallback(
    () => sidebar?.dispatch({ type: "workspaceMoved" }),
    [sidebar],
  )
  const actions = useRowActions(refresh, leave, { place, question })
  const projectName = channels.find((channel) => channel.id === project)?.name
  const folderName = shelf.folders.nameOf(folder)
  const openCopy = useOpenCopy(useArtifactPorts().source)
  const copying = useCopyFromLink(shelf, channels, (copy) => {
    clear()
    refresh()
    openCopy(copy)
  })
  const making = {
    ...folderMaking(shelf, clear),
    ...copying.making,
    ...artifactMaking(shelf, openTab ?? undefined),
  }
  return (
    <LibraryArea making={making}>
      <div className="library-page" data-library-page>
        <div className="library-head">
          {project !== null || folder !== null ? (
            <nav className="library-crumb" aria-label="Library">
              <button
                type="button"
                className="library-crumb-back"
                onClick={() => go({ type: "top" })}
              >
                Library
              </button>
              <DesktopIcon name="chevronRight" size={14} />
              {folder !== null && projectName !== undefined ? (
                <>
                  <button
                    type="button"
                    className="library-crumb-back"
                    onClick={() => go({ type: "up" })}
                  >
                    {projectName}
                  </button>
                  <DesktopIcon name="chevronRight" size={14} />
                </>
              ) : null}
            </nav>
          ) : null}
          <h1 className="library-title">{folderName ?? projectName ?? "Library"}</h1>
          <SearchField
            className="library-search"
            aria-label="Search artifacts"
            placeholder="Search"
            maxLength={artifactBounds.libraryQueryCharacters}
            value={typed}
            onValueChange={setTyped}
          />
          <LibraryAdd making={making} button={copying.add} />
        </div>
        <div className="library-bar">
          {project === null && folder === null ? (
            <Tabs
              className="library-places"
              value={tab}
              onValueChange={(value) => go({ type: "tab", tab: tabOf(value) })}
            >
              <TabsList aria-label="Library" className="library-tabs">
                {(Object.keys(libraryTabs) as LibraryTab[]).map((each) => (
                  <TabsTrigger key={each} value={each} className="library-tab">
                    {libraryTabs[each]}
                  </TabsTrigger>
                ))}
              </TabsList>
            </Tabs>
          ) : null}
          {browsing ? null : (
            <LibraryFilters
              feed={feed}
              question={question}
              onQuestion={setQuestion}
              layout={layout}
              onLayout={setLayout}
              shelf={shelf}
            />
          )}
        </div>
        {browsing ? (
          <ProjectFolders
            projects={projects}
            query={question.query}
            onOpen={(opened) => go({ type: "project", project: opened })}
          />
        ) : (
          <>
            <FolderGrid shelf={shelf} />
            <LibraryResults
              question={scoped}
              feed={feed}
              layout={layout}
              scoped={project !== null}
              actions={actions}
              shelf={shelf}
              onMore={wantMore}
              onAgain={refresh}
            />
          </>
        )}
        {copying.box}
      </div>
    </LibraryArea>
  )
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
            <span className="library-folder-art" aria-hidden="true">
              <ProjectFolder id={project.id} name={project.name} />
            </span>
            <span className="library-folder-name">{project.name}</span>
          </button>
        </li>
      ))}
    </ul>
  )
}

export default LibraryPage
