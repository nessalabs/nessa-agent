import type { FilePart } from "../../model/transcript"
import { useArtifactBody } from "./artifact-body"
import { ArtifactGlyph } from "./artifact-glyph"
import { artifactKind, artifacts, artifactTitle, useOpenArtifact } from "./open-artifact"
import "./artifacts.css"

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
  const { text } = useArtifactBody(sessionId, file)
  const open = useOpenArtifact(sessionId)
  const shown = open?.file.name === file.name
  const kind = artifactKind(file) ?? "markdown"
  return (
    <button
      type="button"
      className="artifact-chip"
      data-artifact-chip={file.name}
      data-artifact-kind={kind}
      aria-pressed={shown}
      onClick={() => artifacts.open(sessionId, file)}
    >
      <span className="artifact-chip-tile">
        <ArtifactGlyph kind={kind} className="artifact-chip-icon" />
      </span>
      <span className="artifact-chip-text">
        <span className="artifact-chip-title">{artifactTitle(file, text)}</span>
        <span className="artifact-chip-meta">
          {kind === "html" ? "Page · HTML" : "Document · Markdown"}
        </span>
      </span>
    </button>
  )
}
