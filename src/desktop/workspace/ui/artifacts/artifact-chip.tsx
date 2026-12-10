import { useMemo } from "react"
import { openArtifact } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChatView } from "../../adapters/store/selectors"
import { artifactKindOf } from "../../model/artifacts"
import type { FilePart } from "../../model/transcript"
import { artifactTitle } from "./artifact-document"
import { ArtifactGlyph } from "./artifact-glyph"
import { useArtifactText, versionOfFile } from "./use-artifact"
import "./artifacts.css"

export function isArtifact(file: FilePart): boolean {
  return artifactKindOf(file) !== "file"
}

export function ArtifactChips({
  sessionId,
  files,
}: {
  sessionId: string
  files: readonly FilePart[]
}) {
  return (
    <div className="artifact-chips" data-artifact-chips="">
      {files.map((file, index) => (
        <ArtifactChip key={`${file.digest}:${index}`} sessionId={sessionId} file={file} />
      ))}
    </div>
  )
}

function ArtifactChip({ sessionId, file }: { sessionId: string; file: FilePart }) {
  const dispatch = useWorkspaceDispatch()
  const key = useMemo(
    () => ({ sessionId, artifactId: file.artifactId }),
    [sessionId, file.artifactId],
  )
  const version = useMemo(() => versionOfFile(file), [file])
  const { text } = useArtifactText(key, version)
  const shown = useWorkspaceSelector((state) => {
    const view = selectChatView(state)
    return (
      view?.kind === "artifact" &&
      view.sessionId === sessionId &&
      view.artifactId === file.artifactId
    )
  })
  const kind = artifactKindOf(file)
  return (
    <button
      type="button"
      className="artifact-chip"
      data-artifact-chip={file.name}
      data-published-file={file.name}
      data-artifact-kind={kind}
      aria-pressed={shown}
      onClick={() => dispatch(openArtifact({ sessionId, artifactId: file.artifactId }))}
    >
      <span className="artifact-chip-tile">
        <ArtifactGlyph
          kind={kind === "page" ? "html" : "markdown"}
          className="artifact-chip-icon"
        />
      </span>
      <span className="artifact-chip-text">
        <span className="artifact-chip-title">
          {artifactTitle(file.name, text, kind)}
        </span>
        <span className="artifact-chip-meta">
          {kind === "page" ? "Page · HTML" : "Document · Markdown"}
        </span>
      </span>
    </button>
  )
}
