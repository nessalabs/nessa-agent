import { Suspense, useCallback, useEffect, useState } from "react"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import { useCloudSources } from "../../cloud"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"

const askedShareBox = lazySurface("Share", () => import("./asked-share-box"))

export interface ShareAsk {
  readonly artifact: ArtifactRef
  readonly name: string
}

export function openShareBox(asked: ShareAsk) {
  desktopEventBus.emit("share-artifact", asked)
}

export function ShareBoxHost() {
  const { publish } = useCloudSources()
  const [asked, setAsked] = useState<ShareAsk | null>(null)
  const close = useCallback(() => setAsked(null), [])
  useEffect(() => desktopEventBus.on("share-artifact", setAsked), [])
  return publish && asked ? (
    <SurfaceBoundary key={artifactRefKey(asked.artifact)} place="overlay" onClose={close}>
      <Suspense fallback={null}>
        <askedShareBox.Surface source={publish} asked={asked} onClose={close} />
      </Suspense>
    </SurfaceBoundary>
  ) : null
}
