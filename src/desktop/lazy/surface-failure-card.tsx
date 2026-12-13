import type { ReactNode } from "react"
import { ClipboardProvider } from "../../conversation"
import { SurfaceBoundary } from "./lazy-surface"

export const crashed = new TypeError(
  "Cannot read properties of undefined (reading 'body')",
)

function Broken({ error }: { error: unknown }): ReactNode {
  throw error
}

export function Card({ error, overlay }: { error: unknown; overlay?: boolean }) {
  return (
    <div style={{ blockSize: 360 }}>
      <ClipboardProvider write={(text) => navigator.clipboard.writeText(text)}>
        {overlay ? (
          <SurfaceBoundary place="overlay" onClose={() => {}}>
            <Broken error={error} />
          </SurfaceBoundary>
        ) : (
          <SurfaceBoundary place="inline">
            <Broken error={error} />
          </SurfaceBoundary>
        )}
      </ClipboardProvider>
    </div>
  )
}
