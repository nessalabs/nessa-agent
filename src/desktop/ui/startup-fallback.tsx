import { useEffect } from "react"
import { quitNessa, restartNessa } from "../../host"
import { StartupScreen } from "../../startup/ui/startup-screen"
import { useWorkspaceSelector } from "../workspace/adapters/store/hooks"
import { selectFailure, selectFailureStages } from "../workspace/adapters/store/selectors"
import { readFailureCopy } from "../workspace/ui/failure-copy"
import { startupFailureCode } from "../workspace/ui/startup-failure"

export function StartupFallback() {
  const failure = useWorkspaceSelector(selectFailure)
  const stages = useWorkspaceSelector(selectFailureStages)
  const code = startupFailureCode(failure)
  useEffect(() => {
    if (!failure || !code) return
    console.error(`[nessa] ${readFailureCopy(failure, "index", stages)}`)
  }, [failure, stages, code])
  if (!code) return null
  return (
    <StartupScreen
      code={code}
      onRestart={() => void restartNessa()}
      onQuit={() => void quitNessa()}
    />
  )
}
