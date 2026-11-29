import { useEffect } from "react"
import { startupCode } from "../../host/startup-refusals"
import type { HostStartup, InstallSnapshot } from "../application/ports"
import { InstallRequired } from "./install-required"
import { StartupScreen } from "./startup-screen"

/**
 * What the panel shows when the host could not put itself together.
 * Generic refusals show Restart and Quit and log the technical reason.
 */
export function StartupRefused({
  startup,
  onTryAgain,
  onQuit,
  onMoveToApplications,
  observeInstall,
}: {
  startup: Exclude<HostStartup, { state: "ready" }>
  onTryAgain: () => void
  onQuit: () => void
  onMoveToApplications: (expectedRevision: number) => Promise<InstallSnapshot | null>
  observeInstall: (after: number | null) => Promise<InstallSnapshot | null>
}) {
  const details = startup.state === "refused" ? startup.details : undefined
  useEffect(() => {
    if (details) console.error(`[nessa] ${details}`)
  }, [details])
  if (startup.state === "install-required")
    return (
      <InstallRequired
        move={onMoveToApplications}
        observe={observeInstall}
        onQuit={onQuit}
      />
    )
  return (
    <StartupScreen code={startupCode("host")} onRestart={onTryAgain} onQuit={onQuit} />
  )
}
