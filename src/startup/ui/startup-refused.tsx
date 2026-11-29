import { useEffect } from "react"
import { startupCode, startupRefusalSentence } from "../../host/startup-refusals"
import type { HostStartup } from "../application/ports"
import { StartupScreen } from "./startup-screen"

/**
 * What the panel shows when the host could not put itself together.
 * The same calm screen as every other startup failure: the shared line, the
 * code, Restart and Quit. The technical reason is logged (ADR 221); the
 * screen does not show it.
 */
export function StartupRefused({
  startup,
  onTryAgain,
  onQuit,
}: {
  startup: Exclude<HostStartup, { state: "ready" }>
  onTryAgain: () => void
  onQuit: () => void
}) {
  const details = startup.state === "refused" ? startup.details : undefined
  useEffect(() => {
    if (details) console.error(`[nessa] ${details}`)
  }, [details])
  if (startup.state === "install-required")
    return (
      <StartupScreen
        code={startupCode("install-required")}
        line={startupRefusalSentence("install-required")}
        onQuit={onQuit}
      />
    )
  return (
    <StartupScreen code={startupCode("host")} onRestart={onTryAgain} onQuit={onQuit} />
  )
}
