import { Suspense } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { closeShare } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectShareDialog } from "../../adapters/store/selectors"

export const shareDialogSurface = lazySurface("Share", () => import("./share-dialog"))

export function ShareDialogHost() {
  const dialog = useWorkspaceSelector(selectShareDialog)
  const dispatch = useWorkspaceDispatch()
  if (!dialog) return null
  return (
    <SurfaceBoundary
      className="desktop-surface-failure"
      onClose={() => dispatch(closeShare())}
    >
      <Suspense fallback={null}>
        <shareDialogSurface.Surface key={dialog.opening} dialog={dialog} />
      </Suspense>
    </SurfaceBoundary>
  )
}
