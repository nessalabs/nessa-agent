import { openArtifact } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChatView } from "../../adapters/store/selectors"
import { artifactKindOf, artifactTitleOf, type ArtifactKind } from "../../model/artifacts"
import type { FilePart } from "../../model/transcript"
import { ArtifactGlyph } from "./artifact-glyph"
import "./artifacts.css"

const chipMeta: Readonly<Record<ArtifactKind, string>> = {
  document: "Document · Markdown",
  page: "Page · HTML",
  dashboard: "Dashboard · Data",
  investigation: "Investigation",
  file: "File",
}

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
    <div
      className="artifact-chips"
      data-artifact-chips=""
      data-grouped={files.length > 1 ? "" : undefined}
    >
      {files.map((file, index) => (
        <ArtifactChip key={`${file.digest}:${index}`} sessionId={sessionId} file={file} />
      ))}
    </div>
  )
}

function ArtifactChip({ sessionId, file }: { sessionId: string; file: FilePart }) {
  const dispatch = useWorkspaceDispatch()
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
        <ArtifactGlyph kind={kind} className="artifact-chip-icon" />
      </span>
      <span className="artifact-chip-text">
        <span className="artifact-chip-title">{artifactTitleOf(file)}</span>
        <span className="artifact-chip-meta">{chipMeta[kind]}</span>
      </span>
    </button>
  )
}
