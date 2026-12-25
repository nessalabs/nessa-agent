import { Suspense, useCallback, useEffect, useState } from "react"
import { useCloudSources } from "../../cloud"
import { artifactRefKey, type ArtifactRef } from "../../cloud/model/artifact-ref"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"

const askedShareBox = lazySurface("Share", () => import("./asked-share-box"))

const openEvent = "nessa-share-artifact"

export interface ShareAsk {
  readonly artifact: ArtifactRef
  readonly name: string
}

export function openShareBox(asked: ShareAsk) {
  window.dispatchEvent(new CustomEvent<ShareAsk>(openEvent, { detail: asked }))
}

export function ShareBoxHost() {
  const { publish } = useCloudSources()
  const [asked, setAsked] = useState<ShareAsk | null>(null)
  const close = useCallback(() => setAsked(null), [])
  useEffect(() => {
    const open = (event: Event) => {
      if (event instanceof CustomEvent) setAsked(event.detail as ShareAsk)
    }
    window.addEventListener(openEvent, open)
    return () => window.removeEventListener(openEvent, open)
  }, [])
  return publish && asked ? (
    <SurfaceBoundary key={artifactRefKey(asked.artifact)} place="overlay" onClose={close}>
      <Suspense fallback={null}>
        <askedShareBox.Surface source={publish} asked={asked} onClose={close} />
      </Suspense>
    </SurfaceBoundary>
  ) : null
}
