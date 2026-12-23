import { artifactBounds } from "@nessa/client/internal"
import { useMemo, useReducer, useState } from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectReadableGateways } from "../../workspace/adapters/store/selectors"
import { everything, type LibraryQuestion } from "../model/library-ask"
import { projectPlace, stepLibraryPlace } from "../model/library-place"
import { DesktopIcon } from "../../ui/icons"
import { LibraryFilters } from "./library-filters"
import type { LibraryRow } from "../model/library-row"
import {
  artifactMaking,
  FolderGrid,
  folderMaking,
  LibraryAdd,
  LibraryArea,
} from "./library-folders"
import { LibraryResults } from "./library-gallery"
import { layoutPreference, useRowActions, useTypedQuery } from "./library-page"
import { useLibraryFeed } from "./use-library-feed"
import { useLibraryShelf } from "./use-library-shelf"
import "./library.css"

const stay = () => {}

export function ProjectArtifacts({
  project,
  openAlone,
}: {
  project: string
  openAlone?: (row: LibraryRow) => void
}) {
  const connected = useWorkspaceSelector(selectReadableGateways)
  const [question, setQuestion] = useState<LibraryQuestion>(everything)
  const control = useReducer(stepLibraryPlace, project, projectPlace)
  const [place, go] = control
  const { folder } = place
  const [layout, setLayout] = layoutPreference.usePreference()
  const scoped: LibraryQuestion = useMemo(
    () => ({ ...question, scope: { kind: "project", project }, folder }),
    [question, project, folder],
  )
  const view = useLibraryFeed(scoped, connected)
  const { feed, wantMore, refresh } = view
  const shelf = useLibraryShelf(view, scoped, control)
  const actions = useRowActions(refresh, stay, openAlone ? { openAlone } : {})
  const [typed, setTyped] = useTypedQuery(question, setQuestion)
  const making = {
    ...folderMaking(shelf, () => {
      setTyped("")
      setQuestion(everything)
    }),
    ...artifactMaking(shelf, openAlone),
  }
  return (
    <LibraryArea making={making}>
      <div className="library-page library-in-project" data-project-artifacts={project}>
        <div className="library-head">
          {folder !== null ? (
            <nav className="library-crumb" aria-label="Artifacts">
              <button
                type="button"
                className="library-crumb-back"
                onClick={() => go({ type: "up" })}
              >
                Artifacts
              </button>
              <DesktopIcon name="chevronRight" size={14} />
            </nav>
          ) : null}
          <h1 className="library-title">{shelf.folders.nameOf(folder) ?? "Artifacts"}</h1>
          <SearchField
            className="library-search"
            aria-label="Search artifacts"
            placeholder="Search"
            maxLength={artifactBounds.libraryQueryCharacters}
            value={typed}
            onValueChange={setTyped}
          />
          <LibraryAdd making={making} />
        </div>
        <LibraryFilters
          feed={feed}
          question={question}
          onQuestion={setQuestion}
          layout={layout}
          onLayout={setLayout}
          shelf={shelf}
        />
        <FolderGrid shelf={shelf} />
        <LibraryResults
          question={question}
          feed={feed}
          layout={layout}
          scoped
          actions={actions}
          shelf={shelf}
          onMore={wantMore}
          onAgain={refresh}
        />
      </div>
    </LibraryArea>
  )
}

export default ProjectArtifacts
