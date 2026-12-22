import { Suspense, type ComponentProps } from "react"
import { useCloudSources, useHeld } from "../../cloud"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import { lazySurface } from "../../lazy/lazy-surface"
import type { PublishSource } from "../application/ports"
import type { PublishStanding } from "../model/page"
import type { DraftStrip } from "./draft-strip"

const draftStrip = lazySurface<ComponentProps<typeof DraftStrip>>("Draft", () =>
  import("./draft-strip").then((module) => ({ default: module.DraftStrip })),
)

export function ArtifactDraft({ artifact }: { artifact: ArtifactRef }) {
  const { publish } = useCloudSources()
  return publish ? <Draft source={publish} artifact={artifact} /> : null
}

function Draft({ source, artifact }: { source: PublishSource; artifact: ArtifactRef }) {
  const { read } = useHeld<PublishStanding>(`draft:${artifactRefKey(artifact)}`, {
    read: () => source.standing(artifact),
    follow: (changed) => source.follow(changed),
  })
  const standing = read.kind === "read" ? read.value : undefined
  if (standing?.kind !== "page" || !standing.page.draft) return null
  return (
    <Suspense fallback={null}>
      <draftStrip.Surface page={standing.page} />
    </Suspense>
  )
}
