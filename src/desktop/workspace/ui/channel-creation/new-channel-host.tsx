import { Suspense } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { closeChannelCreation } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannelCreation } from "../../adapters/store/selectors"
import { projectMockOn } from "../../../issues/fixture/parking-mock"

export const newChannelSurface = lazySurface("New project", () =>
  projectMockOn ? import("./new-project-dialog") : import("./new-channel"),
)

export function NewChannelHost() {
  const flow = useWorkspaceSelector(selectChannelCreation)
  const dispatch = useWorkspaceDispatch()
  if (!flow) return null
  return (
    <SurfaceBoundary place="overlay" onClose={() => dispatch(closeChannelCreation())}>
      <Suspense fallback={null}>
        <newChannelSurface.Surface flow={flow} />
      </Suspense>
    </SurfaceBoundary>
  )
}
