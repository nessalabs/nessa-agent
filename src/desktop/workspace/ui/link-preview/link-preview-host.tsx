import { Suspense } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import type { LinkLanding } from "../../adapters/store/link-commands"
import { selectLinkPreview } from "../../adapters/store/selectors"
import { workspaceActions } from "../../adapters/store/slice"

export const linkPreviewSurface = lazySurface(
  "Link preview",
  () => import("./link-preview"),
)

export function LinkPreviewHost({ landing }: { landing: LinkLanding }) {
  const preview = useWorkspaceSelector(selectLinkPreview)
  const dispatch = useWorkspaceDispatch()
  if (!preview) return null
  const { id } = preview
  return (
    <SurfaceBoundary
      key={id}
      place="overlay"
      onClose={() =>
        dispatch(workspaceActions.linkPreviewStepped({ kind: "closed", id }))
      }
    >
      <Suspense fallback={null}>
        <linkPreviewSurface.Surface preview={preview} landing={landing} />
      </Suspense>
    </SurfaceBoundary>
  )
}
