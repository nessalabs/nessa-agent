import { Suspense } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectShareDialog } from "../../adapters/store/selectors"

export const shareDialogSurface = lazySurface("Share", () => import("./share-dialog"))

export function ShareDialogHost() {
  const dialog = useWorkspaceSelector(selectShareDialog)
  if (!dialog) return null
  return (
    <SurfaceBoundary className="desktop-surface-failure">
      <Suspense fallback={null}>
        <shareDialogSurface.Surface key={dialog.opening} dialog={dialog} />
      </Suspense>
    </SurfaceBoundary>
  )
}
