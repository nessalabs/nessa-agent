import { useEffect, useReducer, useRef } from "react"
import { startupRefusalSentence } from "../../host/startup-refusals"
import type { AppInstallOutcome, InstallSnapshot } from "../application/ports"
import "../../host/startup-screen.css"

type Observation = "checking" | "connected" | "disconnected" | "unavailable"
type InstallStatus =
  | Exclude<Observation, "connected">
  | "idle"
  | "unconfirmed"
  | "copying"
  | "closing"
  | AppInstallOutcome

type InstallPrompt = {
  snapshot: InstallSnapshot | null
  observation: Observation
  session: number
  requestedAt: number | null
}

type InstallEvent =
  | { type: "check" }
  | {
      type: "observation"
      session: number
      observation: Observation
      snapshot?: InstallSnapshot
    }
  | { type: "request"; revision: number }
  | { type: "reply"; revision: number; snapshot: InstallSnapshot | null }

function updatePrompt(current: InstallPrompt, event: InstallEvent): InstallPrompt {
  switch (event.type) {
    case "check":
      return { ...current, observation: "checking", session: current.session + 1 }
    case "request":
      return { ...current, requestedAt: event.revision }
    case "observation": {
      if (event.session !== current.session) return current
      const retainedRevision = current.snapshot?.revision ?? -1
      if (event.snapshot && event.snapshot.revision < retainedRevision) return current
      return {
        ...current,
        observation: event.observation,
        snapshot:
          event.snapshot && event.snapshot.revision > retainedRevision
            ? event.snapshot
            : current.snapshot,
      }
    }
    case "reply":
      if (event.snapshot) {
        return event.snapshot.revision > (current.snapshot?.revision ?? -1)
          ? { ...current, snapshot: event.snapshot }
          : current
      }
      return current.snapshot?.revision === event.revision
        ? { ...current, observation: "unavailable" }
        : current
  }
}

function promptStatus({
  snapshot,
  requestedAt,
  observation,
}: InstallPrompt): InstallStatus {
  if (snapshot?.state === "closing" || snapshot?.state === "copying")
    return snapshot.state
  if (
    snapshot?.state === "settled" &&
    (snapshot.outcome !== "failed" || requestedAt !== snapshot.revision)
  )
    return snapshot.outcome
  if (observation === "unavailable") return observation
  if (snapshot && requestedAt === snapshot.revision) return "unconfirmed"
  if (observation !== "connected") return observation
  return "idle"
}

export function InstallRequired({
  move,
  observe,
  onQuit,
}: {
  move: (expectedRevision: number) => Promise<InstallSnapshot | null>
  observe: (after: number | null) => Promise<InstallSnapshot | null>
  onQuit: () => void
}) {
  const [prompt, dispatch] = useReducer(updatePrompt, {
    snapshot: null,
    observation: "checking",
    session: 0,
    requestedAt: null,
  })
  const { observation, session, snapshot } = prompt
  const lastDispatched = useRef<number | null>(null)

  useEffect(() => {
    let active = true
    async function follow() {
      let after: number | null = null
      while (active) {
        const next = await observe(after)
        if (!active) return
        if (!next) {
          dispatch({ type: "observation", session, observation: "unavailable" })
          return
        }
        if (after !== null && next.revision < after) continue
        after = next.revision
        dispatch({
          type: "observation",
          session,
          observation: "connected",
          snapshot: next,
        })
        if (
          next.state === "closing" ||
          (next.state === "settled" && next.outcome !== "failed")
        )
          return
      }
    }
    void follow().catch(() => {
      if (active) dispatch({ type: "observation", session, observation: "disconnected" })
    })
    return () => {
      active = false
    }
  }, [observe, session])

  function checkStatus() {
    dispatch({ type: "check" })
  }

  const status = promptStatus(prompt)
  const mayMove =
    observation === "connected" && (status === "idle" || status === "failed")
  async function copy() {
    if (!snapshot || !mayMove) return
    const revision = snapshot.revision
    if (lastDispatched.current === revision) return
    lastDispatched.current = revision
    dispatch({ type: "request", revision })
    try {
      dispatch({ type: "reply", revision, snapshot: await move(revision) })
    } catch {
      return
    }
  }

  const canCancel = status !== "copying" && status !== "closing"
  const canCheck =
    status === "checking" ||
    status === "unconfirmed" ||
    status === "disconnected" ||
    status === "copying" ||
    (status === "failed" && observation !== "connected")
  const text = message(status, mayMove)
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
        {status !== "checking" &&
          (status === "idle" ? "Move to Applications is available." : text)}
      </span>
      <div data-nessa-install-actions="">
        <button type="button" disabled={!canCancel} onClick={onQuit}>
          {status === "installed" ? "Done" : "Cancel"}
        </button>
        {canCheck && (
          <button
            type="button"
            data-nessa-startup-install-action=""
            onClick={checkStatus}
          >
            Check status
          </button>
        )}
        {mayMove && (
          <button
            type="button"
            data-nessa-startup-install-action=""
            onClick={() => void copy()}
          >
            Move to Applications
          </button>
        )}
      </div>
    </main>
  )
}

function message(status: InstallStatus, mayMove: boolean): string {
  switch (status) {
    case "idle":
    case "checking":
    case "closing":
      return startupRefusalSentence("install-required")
    case "copying":
      return "Moving Nessa to Applications…"
    case "unconfirmed":
      return "Nessa hasn’t confirmed the move. Check its status or cancel."
    case "installed":
      return "Nessa is in Applications. Open it from there."
    case "existing":
      return "There’s already an item named Nessa.app in Applications. It wasn’t replaced."
    case "failed":
      return mayMove
        ? "Nessa couldn’t be copied. You can try Move to Applications again."
        : "Nessa couldn’t be copied. Cancel and drag it into Applications in Finder."
    case "unavailable":
      return "Drag Nessa into Applications in Finder to continue."
    case "disconnected":
      return "Nessa couldn’t check the copy. Check its status or open Applications in Finder."
    default:
      return "Nessa couldn’t confirm the copy. Check Applications before trying again."
  }
}
