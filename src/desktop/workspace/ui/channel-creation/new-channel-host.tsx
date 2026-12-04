import { Suspense } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannelCreation } from "../../adapters/store/selectors"

export const newChannelSurface = lazySurface("New project", () => import("./new-channel"))

export function NewChannelHost() {
  const flow = useWorkspaceSelector(selectChannelCreation)
  if (!flow) return null
  return (
    <SurfaceBoundary className="desktop-surface-failure">
      <Suspense fallback={null}>
        <newChannelSurface.Surface flow={flow} />
      </Suspense>
    </SurfaceBoundary>
  )
}
