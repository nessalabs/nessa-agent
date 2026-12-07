import { useContext, useEffect, useRef, useState } from "react"
import { AgentLaunchSource, AgentStartedSource } from "@nessa/client"
import { hasNativeHost, restartNessa } from "../../../host"
import { waitsForRestart, type LaunchSourceRow } from "../adapters/launch-sources-gateway"
import { Group, ItemRow, RowAction, Toggle } from "./settings-controls"
import { LaunchSourcesContext } from "./settings-wiring"

/**
 * Settings › Advanced › Mock agents: one switch per agent that, on, starts the
 * agent's mock instead of its own program the next time Nessa starts. The
 * gateway reads the choice once at start, so a row whose choice differs from
 * what this run started says so, and Restart Nessa applies it. Another client
 * can change the choice, so the rows read it again when the window regains
 * focus or becomes visible.
 */

const note =
  "A mock plays scripted turns with no account and sends nothing to the agent's company. Changes apply when Nessa restarts."

type Phase =
  | { readonly kind: "absent" }
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | {
      readonly kind: "ready"
      readonly rows: readonly LaunchSourceRow[]
      readonly saving?: string
      readonly failed?: string
    }

type Request = { readonly kind: "read" } | { readonly kind: "save" }

export function LaunchSourceRows() {
  const gateway = useContext(LaunchSourcesContext)
  const [phase, setPhase] = useState<Phase>({ kind: "absent" })
  const [restarting, setRestarting] = useState(false)
  const latest = useRef<Request>({ kind: "read" })
  useEffect(() => {
    if (!gateway) return
    let current = true
    const read = () => {
      if (latest.current.kind === "save") return
      const request: Request = { kind: "read" }
      latest.current = request
      void gateway.read().then((outcome) => {
        if (!current || request !== latest.current) return
        setPhase(outcome.ok ? { kind: "ready", rows: outcome.rows } : { kind: "unread" })
      })
    }
    setPhase({ kind: "reading" })
    read()
    const onFocus = () => read()
    const onVisible = () => {
      if (document.visibilityState === "visible") read()
    }
    window.addEventListener("focus", onFocus)
    document.addEventListener("visibilitychange", onVisible)
    return () => {
      current = false
      latest.current = { kind: "read" }
      window.removeEventListener("focus", onFocus)
      document.removeEventListener("visibilitychange", onVisible)
    }
  }, [gateway])
  const set = (agent: string, mock: boolean) => {
    if (!gateway || phase.kind !== "ready" || latest.current.kind === "save") return
    const request: Request = { kind: "save" }
    latest.current = request
    const previous = phase.rows
    const source = mock ? AgentLaunchSource.Mock : AgentLaunchSource.Default
    setPhase({
      kind: "ready",
      rows: previous.map((row) =>
        row.agent === agent ? { ...row, stored: source } : row,
      ),
      saving: agent,
    })
    void gateway.set(agent, source, crypto.randomUUID()).then(async (outcome) => {
      if (request !== latest.current) return
      const again = await gateway.read()
      if (request !== latest.current) return
      latest.current = { kind: "read" }
      if (again.ok)
        setPhase({
          kind: "ready",
          rows: again.rows,
          failed: outcome.ok ? undefined : agent,
        })
      else setPhase(outcome.ok ? { kind: "ready", rows: previous } : { kind: "unread" })
    })
  }
  const live = gateway ? phase : ({ kind: "absent" } as const)
  if (live.kind !== "ready") {
    const detail =
      live.kind === "absent"
        ? "Not available in this window."
        : live.kind === "reading"
          ? "Loading"
          : "Couldn’t read this"
    return (
      <Group note={note}>
        <ItemRow
          data-setting="mock-agents"
          label="Mock agents"
          detail={detail}
          unavailable
        />
      </Group>
    )
  }
  const pending = live.rows.some(waitsForRestart)
  return (
    <>
      <Group note={note}>
        {live.rows.map((row) => (
          <ItemRow
            key={row.agent}
            data-setting={`${row.agent}-launch-source`}
            label={`${row.name} mock`}
            detail={rowDetail(row, live.failed === row.agent)}
            control={
              <Toggle
                checked={row.stored === AgentLaunchSource.Mock}
                disabled={live.saving !== undefined}
                onChange={(on) => set(row.agent, on)}
              />
            }
          />
        ))}
      </Group>
      {pending && hasNativeHost() ? (
        <Group>
          <ItemRow
            data-setting="launch-source-restart"
            label="Restart Nessa"
            detail="Starts each agent from its chosen program."
            control={
              <RowAction
                disabled={restarting}
                data-action="restart-nessa"
                onClick={() => {
                  setRestarting(true)
                  void restartNessa().finally(() => setRestarting(false))
                }}
              >
                Restart
              </RowAction>
            }
          />
        </Group>
      ) : null}
    </>
  )
}

/** A word of state, only where there is one to say. */
function rowDetail(row: LaunchSourceRow, failed: boolean): string | undefined {
  if (failed) return "Couldn’t change this"
  if (row.started === undefined) return "Not set up"
  if (waitsForRestart(row))
    return row.stored === AgentLaunchSource.Mock
      ? "Mock after restart"
      : "Real agent after restart"
  if (row.started === AgentStartedSource.MockMissing) return "Mock not found"
  if (row.started === AgentStartedSource.Mock) return "Running the mock"
  return undefined
}
