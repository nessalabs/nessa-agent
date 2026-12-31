import { Suspense } from "react"
import type { PageFrame } from "../../../../conversation"
import { lazySurface, SurfaceBoundary } from "../../../lazy/lazy-surface"
import type { SandboxOrigin } from "../application/ports"

const agentPage = lazySurface("Page", () => import("./agent-page"))

export function agentPageFrame(sandbox: SandboxOrigin): PageFrame {
  return function AgentPageFrame(page) {
    return (
      <SurfaceBoundary place="inline">
        <Suspense fallback={null}>
          <agentPage.Surface {...page} sandbox={sandbox} />
        </Suspense>
      </SurfaceBoundary>
    )
  }
}
