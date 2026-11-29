import { useEffect, useRef, useState } from "react"
import { startupRefusalSentence } from "../../host/startup-refusals"
import type { AppInstallOutcome } from "../application/ports"
import "../../host/startup-screen.css"

type InstallStatus = "checking" | "idle" | "copying" | AppInstallOutcome

export function InstallRequired({
  move,
  observe,
  onQuit,
}: {
  move: () => Promise<AppInstallOutcome>
  observe: () => Promise<AppInstallOutcome | null>
  onQuit: () => void
}) {
  const [status, setStatus] = useState<InstallStatus>("checking")
  const inFlight = useRef(false)

  useEffect(() => {
    let active = true
    void observe().then(
      (settled) => {
        if (active) setStatus(settled ?? "idle")
      },
      () => {
        if (active) setStatus("uncertain")
      },
    )
    return () => {
      active = false
    }
  }, [observe])

  async function copy() {
    if (inFlight.current) return
    inFlight.current = true
    setStatus("copying")
    try {
      const outcome = await move()
      setStatus(outcome === "busy" ? ((await observe()) ?? "uncertain") : outcome)
    } catch {
      setStatus("uncertain")
    } finally {
      inFlight.current = false
    }
  }

  const pending = status === "copying" || status === "checking"
  const offerCopy = pending || status === "idle" || status === "failed"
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
        {status === "idle" || status === "checking" ? "" : text}
      </span>
      <div data-nessa-install-actions="">
        <button type="button" disabled={pending} onClick={onQuit}>
          {status === "installed" ? "Done" : "Cancel"}
        </button>
        {offerCopy && (
          <button
            type="button"
            data-nessa-startup-install-action=""
            disabled={pending}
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
    case "checking":
      return startupRefusalSentence("install-required")
    case "copying":
      return "Moving Nessa to Applications…"
    case "installed":
      return "Nessa is in Applications. Open it from there."
    case "existing":
      return "There’s already an item named Nessa.app in Applications. It wasn’t replaced."
    case "failed":
      return "Nessa couldn’t be copied. Cancel and drag it into Applications in Finder."
    default:
      return "Nessa couldn’t confirm the copy. Check Applications before trying again."
  }
}
