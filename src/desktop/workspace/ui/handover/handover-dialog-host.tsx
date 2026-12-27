import { Suspense } from "react"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import { closeHandoverDialog } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectHandoverDesk } from "../../adapters/store/selectors"

export const handoverDialogSurface = lazySurface(
  "Hand off",
  () => import("./handover-dialog"),
)

export function HandoverDialogHost() {
  const { dialog } = useWorkspaceSelector(selectHandoverDesk)
  const dispatch = useWorkspaceDispatch()
  if (!dialog) return null
  const close = () => dispatch(closeHandoverDialog())
  return (
    <SurfaceBoundary place="overlay" onClose={close}>
      <Suspense fallback={null}>
        <handoverDialogSurface.Surface
          key={`${dialog.asks} ${dialog.sessionId}`}
          dialog={dialog}
          onClose={close}
        />
      </Suspense>
    </SurfaceBoundary>
  )
}
