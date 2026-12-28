import { Suspense, useEffect, type ComponentProps } from "react"
import { lazySurface, SurfaceBoundary } from "../../lazy/lazy-surface"
import { useVoiceController, useVoiceSnapshot } from "./voice-context"
import type { VoiceDock } from "./voice-dock"

const voiceDockSurface = lazySurface<ComponentProps<typeof VoiceDock>>("Voice call", () =>
  import("./voice-dock").then((module) => ({ default: module.VoiceDock })),
)

export function LazyVoiceDock({
  sessionId,
  agent,
  agentName,
}: {
  sessionId: string
  agent?: string
  agentName?: string
}) {
  const controller = useVoiceController()
  const snapshot = useVoiceSnapshot()
  useEffect(() => controller?.show(sessionId), [controller, sessionId])
  const mine = snapshot?.sessionId === sessionId ? snapshot : undefined
  if (!controller || !mine || mine.phase === "idle") return null
  return (
    <SurfaceBoundary place="inline">
      <Suspense fallback={null}>
        <voiceDockSurface.Surface
          sessionId={sessionId}
          agent={agent}
          agentName={agentName}
        />
      </Suspense>
    </SurfaceBoundary>
  )
}
