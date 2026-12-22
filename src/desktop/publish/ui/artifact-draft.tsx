import { Suspense, type ComponentProps } from "react"
import { lazySurface } from "../../lazy/lazy-surface"
import { useSharedArtifact } from "./artifact-sharing"
import type { DraftStrip } from "./draft-strip"

const draftStrip = lazySurface<ComponentProps<typeof DraftStrip>>("Draft", () =>
  import("./draft-strip").then((module) => ({ default: module.DraftStrip })),
)

export function ArtifactDraft() {
  const sharing = useSharedArtifact()?.sharing
  if (sharing?.read.kind !== "read") return null
  const { standing } = sharing.read.value
  if (standing.kind !== "page" || !standing.page.draft) return null
  return (
    <Suspense fallback={null}>
      <draftStrip.Surface sharing={sharing} name={standing.page.name} />
    </Suspense>
  )
}
