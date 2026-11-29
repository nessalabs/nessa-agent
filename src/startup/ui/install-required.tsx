import { useRef, useState } from "react"
import { startupRefusalSentence } from "../../host/startup-refusals"
import type { AppInstallOutcome } from "../application/ports"
import "../../host/startup-screen.css"

type InstallStatus = "idle" | "copying" | AppInstallOutcome

export function InstallRequired({
  move,
  onQuit,
}: {
  move: () => Promise<AppInstallOutcome>
  onQuit: () => void
}) {
  const [status, setStatus] = useState<InstallStatus>("idle")
  const inFlight = useRef(false)

  async function copy() {
    if (inFlight.current) return
    inFlight.current = true
    setStatus("copying")
    try {
      setStatus(await move())
    } catch {
      setStatus("uncertain")
    } finally {
      inFlight.current = false
    }
  }

  const offerCopy = status === "idle" || status === "copying" || status === "failed"
  const text = message(status)
  return (
    <main
      data-nessa-startup-screen=""
      data-nessa-startup-overlay=""
      aria-labelledby="nessa-install-heading"
    >
      <h1 data-nessa-startup-line="" id="nessa-install-heading">
        {text}
      </h1>
      <span role="status" className="sr-only">
        {status === "idle" ? "" : text}
      </span>
      <div data-nessa-install-actions="">
        <button type="button" disabled={status === "copying"} onClick={onQuit}>
          {status === "installed" ? "Done" : "Cancel"}
        </button>
        {offerCopy && (
          <button
            type="button"
            data-nessa-startup-install-action=""
            disabled={status === "copying"}
            onClick={() => void copy()}
          >
            {status === "copying" ? "Moving Nessa…" : "Move to Applications"}
          </button>
        )}
      </div>
    </main>
  )
}

function message(status: InstallStatus): string {
  switch (status) {
    case "idle":
      return startupRefusalSentence("install-required")
    case "copying":
      return "Moving Nessa to Applications…"
    case "installed":
      return "Nessa is in Applications. Open it from there."
    case "existing":
      return "There’s already an item named Nessa.app in Applications. It wasn’t replaced."
    case "busy":
      return "A copy is already in progress. Check Applications before trying again."
    case "failed":
      return "Nessa couldn’t be copied. Cancel and drag it into Applications in Finder."
    default:
      return "Nessa couldn’t confirm the copy. Check Applications before trying again."
  }
}
