import { useEffect, useState, type ReactNode } from "react"
import { ClockProvider } from "../../../../../clock"
import {
  sampleCloud,
  sampleCloudScene,
} from "../../../../cloud/adapters/in-memory/sample-cloud"
import { CloudProvider } from "../../../../cloud/ui/cloud-sources"
import type { PublishSource } from "../../../application/ports"
import type { PublishedPage } from "../../../model/page"
import { useSharing, type Sharing } from "../../use-sharing"

const pageId = "page-trip-planner"
const now = 1_766_400_000_000
const nothing = () => {}
let made = 0
const newId = () => `press-${(made += 1)}`

export type SourceChange = (source: PublishSource) => Partial<PublishSource>

function sample(cloud: string): PublishSource {
  const scene = sampleCloudScene(`?cloud=${cloud}`)
  const { publish } = scene
    ? sampleCloud(scene, { now: () => now, after: () => nothing })
    : {}
  if (!publish) throw new Error(`${cloud} has no publishing`)
  return publish
}

export function Scene({
  cloud,
  change,
  children,
}: {
  cloud: string
  change?: SourceChange
  children: (page: PublishedPage, sharing: Sharing) => ReactNode
}) {
  const [sources] = useState(() => {
    const publish = sample(cloud)
    return { publish: { ...publish, ...change?.(publish) } }
  })
  const [page, setPage] = useState<PublishedPage>()
  useEffect(() => {
    void sample(cloud).page(pageId).then(setPage)
  }, [cloud])
  return (
    <ClockProvider now={() => now} elapsed={() => 0}>
      <CloudProvider sources={sources} newId={newId}>
        {page ? (
          <Shared source={sources.publish}>{(sharing) => children(page, sharing)}</Shared>
        ) : null}
      </CloudProvider>
    </ClockProvider>
  )
}

function Shared({
  source,
  children,
}: {
  source: PublishSource
  children: (sharing: Sharing) => ReactNode
}) {
  return children(useSharing(source, { pageId }))
}
