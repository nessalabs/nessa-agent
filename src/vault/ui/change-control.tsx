import { useEffect, useMemo, useSyncExternalStore } from "react"
import { Button } from "@nessa-ui/react/button"
import { usePortalContainer } from "@nessa-ui/react/lib/portal-container"
import { VaultChangeController } from "../application/change-controller"
import type { VaultSource } from "../application/ports"
import { useVaultForeground, useVaultSource } from "./provider"
import { VaultChangeDialog } from "./change-dialog"
/** Explicit settings action, separate from the protected-use unlock controller. */
export function VaultPassphraseControl() {
  const source = useVaultSource()
  return source ? <MountedChangeControl source={source} /> : null
}
function MountedChangeControl({ source }: { source: VaultSource }) {
  const container = usePortalContainer()
  const controller = useMemo(() => new VaultChangeController(source), [source])
  const view = useSyncExternalStore(controller.subscribe, controller.snapshot)
  const { open, end, ensure } = useVaultForeground(controller.open)
  useEffect(() => () => controller.dispose(), [controller])
  const close = () => {
    controller.close()
    if (controller.snapshot().kind === "closed") end()
  }
  return (
    <>
      <Button
        variant="tinted"
        size="28"
        onClick={() => {
          void open()
        }}
      >
        Change password
      </Button>
      {view.kind !== "closed" ? (
        <VaultChangeDialog
          view={view}
          source={source}
          container={container}
          onSubmit={controller.submit}
          onClose={close}
          onUnlock={() => {
            close()
            void ensure()
          }}
        />
      ) : null}
    </>
  )
}
