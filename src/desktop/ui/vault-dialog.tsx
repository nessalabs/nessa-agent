import { Suspense } from "react"
import type { VaultDialogProps } from "../../vault/ui/dialog"
import { lazySurface, SurfaceBoundary } from "../lazy/lazy-surface"

export const vaultDialogSurface = lazySurface<VaultDialogProps>("Vault", () =>
  import("../../vault/ui/dialog").then((module) => ({ default: module.VaultDialog })),
)

export function WindowVaultDialog(props: VaultDialogProps) {
  return (
    <SurfaceBoundary
      place="overlay"
      onClose={props.actions.cancel}
      container={props.container}
    >
      <Suspense fallback={null}>
        <vaultDialogSurface.Surface {...props} />
      </Suspense>
    </SurfaceBoundary>
  )
}
