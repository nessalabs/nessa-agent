import { artifactBounds } from "@nessa/client"
import { useMemo, useState } from "react"
import { SearchField } from "@nessa-ui/react/search-field"
import { useWorkspaceSelector } from "../../workspace/adapters/store/hooks"
import { selectReadableGateways } from "../../workspace/adapters/store/selectors"
import { everything, type LibraryQuestion } from "../model/library-ask"
import { LibraryFilters, LibraryResults } from "./library-gallery"
import { layoutPreference, useRowActions, useTypedQuery } from "./library-page"
import { useLibraryFeed } from "./use-library-feed"
import "./library.css"

const stay = () => {}

export function ProjectArtifacts({ project }: { project: string }) {
  const connected = useWorkspaceSelector(selectReadableGateways)
  const [question, setQuestion] = useState<LibraryQuestion>(everything)
  const [layout, setLayout] = layoutPreference.usePreference()
  const scoped: LibraryQuestion = useMemo(
    () => ({ ...question, scope: { kind: "project", project } }),
    [question, project],
  )
  const { feed, wantMore, refresh } = useLibraryFeed(scoped, connected)
  const actions = useRowActions(refresh, stay)
  const [typed, setTyped] = useTypedQuery(question, setQuestion)
  return (
    <div className="library-page library-in-project" data-project-artifacts={project}>
      <div className="library-head">
        <h1 className="library-title">Artifacts</h1>
        <SearchField
          className="library-search"
          aria-label="Search artifacts"
          placeholder="Search"
          maxLength={artifactBounds.libraryQueryCharacters}
          value={typed}
          onValueChange={setTyped}
        />
      </div>
      <LibraryFilters
        kinds={feed.kinds}
        question={question}
        onQuestion={setQuestion}
        layout={layout}
        onLayout={setLayout}
      />
      <LibraryResults
        question={question}
        feed={feed}
        layout={layout}
        scoped
        actions={actions}
        onMore={wantMore}
      />
    </div>
  )
}

export default ProjectArtifacts
