import { useEffect, useRef, useState } from "react"
import { startupRefusalSentence } from "../../host/startup-refusals"
import type { AppInstallOutcome, InstallSnapshot } from "../application/ports"
import "../../host/startup-screen.css"

type InstallStatus = "checking" | "idle" | "copying" | "closing" | AppInstallOutcome

export function InstallRequired({
  move,
  observe,
  onQuit,
}: {
  move: () => Promise<InstallSnapshot | null>
  observe: (after: number | null) => Promise<InstallSnapshot | null>
  onQuit: () => void
}) {
  const [snapshot, setSnapshot] = useState<InstallSnapshot | null>(null)
  const [fallback, setFallback] = useState<InstallStatus>("checking")
  const [requestedAt, setRequestedAt] = useState<number | null>(null)
  const inFlight = useRef<number | null>(null)

  useEffect(() => {
    let active = true
    async function follow() {
      let after: number | null = null
      while (active) {
        const next = await observe(after)
        if (!active) return
        if (!next) {
          setFallback("idle")
          return
        }
        after = next.revision
        setSnapshot((current) =>
          !current || next.revision > current.revision ? next : current,
        )
        if (
          next.state === "closing" ||
          (next.state === "settled" && next.outcome !== "failed")
        )
          return
      }
    }
    void follow().catch(() => {
      if (active) {
        setSnapshot((current) => (current?.state === "settled" ? current : null))
        setFallback("uncertain")
      }
    })
    return () => {
      active = false
    }
  }, [observe])

  async function copy() {
    const revision = snapshot?.revision ?? -1
    if (inFlight.current === revision) return
    inFlight.current = revision
    setRequestedAt(revision)
    try {
      const next = await move()
      if (next)
        setSnapshot((current) =>
          !current || next.revision > current.revision ? next : current,
        )
      else setFallback("failed")
    } catch {
      setSnapshot((current) => (current?.state === "idle" ? null : current))
      setFallback("uncertain")
    } finally {
      if (inFlight.current === revision) {
        inFlight.current = null
        setRequestedAt(null)
      }
    }
  }

  const status =
    requestedAt !== null && requestedAt >= (snapshot?.revision ?? -1)
      ? "copying"
      : snapshot?.state === "settled"
        ? snapshot.outcome
        : (snapshot?.state ?? fallback)
  const pending = status === "copying" || status === "checking" || status === "closing"
  const offerCopy =
    status !== "closing" && (pending || status === "idle" || status === "failed")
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
    case "closing":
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
