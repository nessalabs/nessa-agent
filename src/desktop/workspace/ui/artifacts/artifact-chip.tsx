import { AppWindow, FileText } from "lucide-react"
import type { FilePart } from "../../model/transcript"
import { useArtifactBody } from "./artifact-body"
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
  const Icon = artifactKind(file) === "html" ? AppWindow : FileText
  return (
    <button
      type="button"
      className="artifact-chip"
      data-artifact-chip={file.name}
      aria-pressed={shown}
      onClick={() => artifacts.open(sessionId, file)}
    >
      <Icon aria-hidden="true" className="artifact-chip-icon" />
      <span className="artifact-chip-title">{artifactTitle(file, text)}</span>
    </button>
  )
}
