import { lazy, Suspense } from "react"
import type { PageFrame } from "../../../../conversation"
import type { SandboxOrigin } from "../application/ports"

const AgentPage = lazy(() => import("./agent-page"))

export function agentPageFrame(sandbox: SandboxOrigin): PageFrame {
  return function AgentPageFrame(page) {
    return (
      <Suspense fallback={null}>
        <AgentPage {...page} sandbox={sandbox} />
      </Suspense>
    )
  }
}
