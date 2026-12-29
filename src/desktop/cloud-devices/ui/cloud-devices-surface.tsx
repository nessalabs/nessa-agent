import { Suspense } from "react"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"

export const cloudDevicesSurface = lazySurface(
  "Devices on your account",
  () => import("./cloud-devices-dialog"),
)

export function CloudDevices({
  account,
  onClose,
}: {
  account: string
  onClose: () => void
}) {
  return (
    <SurfaceBoundary place="overlay" onClose={onClose}>
      <Suspense fallback={null}>
        <cloudDevicesSurface.Surface account={account} onClose={onClose} />
      </Suspense>
    </SurfaceBoundary>
  )
}
