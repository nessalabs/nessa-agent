import { Suspense, type ComponentProps } from "react"
import { lazySurface } from "../../lazy/lazy-surface"
import { useSharedArtifact } from "./artifact-sharing"
import type { DraftStrip } from "./draft-strip"

const draftStrip = lazySurface<ComponentProps<typeof DraftStrip>>("Draft", () =>
  import("./draft-strip").then((module) => ({ default: module.DraftStrip })),
)

export function ArtifactDraft() {
  const read = useSharedArtifact()?.sharing.read
  const standing = read?.kind === "read" ? read.value.standing : undefined
  if (standing?.kind !== "page" || !standing.page.draft) return null
  return (
    <Suspense fallback={null}>
      <draftStrip.Surface page={standing.page} />
    </Suspense>
  )
}
