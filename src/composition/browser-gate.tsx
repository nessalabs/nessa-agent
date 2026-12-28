import { lazy, Suspense, type ReactNode } from "react"
import type { AppDependencies } from "./dependencies"

const SetupGate = lazy(() =>
  import("../onboarding/ui/setup-gate").then((module) => ({ default: module.SetupGate })),
)

export function BrowserSetupGate({
  dependencies,
  children,
}: {
  dependencies: Pick<AppDependencies, "agents" | "rememberChosenAgent">
  children: ReactNode
}) {
  return (
    <Suspense fallback={null}>
      <SetupGate
        agents={dependencies.agents}
        onHandOver={dependencies.rememberChosenAgent}
      >
        {children}
      </SetupGate>
    </Suspense>
  )
}
