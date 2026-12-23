import { FileGlyph } from "../../../ui/file-glyph/file-glyph"
import type { ArtifactKind } from "../../model/artifacts"

export function ArtifactGlyph({
  kind,
  className,
}: {
  kind: ArtifactKind
  className?: string
}) {
  return <FileGlyph kind={kind} className={className} />
}
