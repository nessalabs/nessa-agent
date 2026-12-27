import { SetupGate } from "../onboarding"
import type { AppDependencies } from "./dependencies"
import type { ReactNode } from "react"

export function BrowserSetupGate({
  dependencies,
  children,
}: {
  dependencies: Pick<AppDependencies, "agents" | "rememberChosenAgent">
  children: ReactNode
}) {
  return (
    <SetupGate agents={dependencies.agents} onHandOver={dependencies.rememberChosenAgent}>
      {children}
    </SetupGate>
  )
}
