import { useContext, useEffect, useRef, useState } from "react"
import { AgentLaunchSource, AgentStartedSource } from "@nessa/client"
import { waitsForRestart, type LaunchSourceRow } from "../adapters/launch-sources-gateway"
import { Group, ItemRow, RowAction, Toggle } from "./settings-controls"
import { LaunchSourcesContext } from "./settings-wiring"

/**
 * Settings › Advanced › Mock agents: one switch per agent that, on, starts the
 * agent's mock instead of its own program the next time Nessa starts. The
 * gateway reads the choice once at start, so a row whose choice differs from
 * what this run started says so, and Restart asks the gateway to start again. Another client
 * can change the choice, and a restart is a new connection, so the rows read
 * it again when the connection comes back and when the window regains focus
 * or becomes visible.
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

/** How often, and how many times, the rows read the gateway again while it
 * restarts, before they say it could not. */
const RESTART_READ_EVERY_MS = 1_000
const RESTART_READS = 30

const wait = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms))

type Request = { readonly kind: "read" } | { readonly kind: "save" }

export function LaunchSourceRows() {
  const gateway = useContext(LaunchSourcesContext)
  const [phase, setPhase] = useState<Phase>({ kind: "absent" })
  const [restart, setRestart] = useState<"idle" | "restarting" | "failed">("idle")
  const mounted = useRef(true)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])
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
    const stopReconnected = gateway.onReconnected(read)
    window.addEventListener("focus", onFocus)
    document.addEventListener("visibilitychange", onVisible)
    return () => {
      current = false
      latest.current = { kind: "read" }
      stopReconnected()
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
      else if (outcome.ok)
        setPhase({
          kind: "ready",
          rows: previous.map((row) =>
            row.agent === agent ? { ...row, stored: source } : row,
          ),
        })
      else setPhase({ kind: "unread" })
    })
  }
  const apply = () => {
    if (!gateway || restart === "restarting") return
    setRestart("restarting")
    void gateway.apply(crypto.randomUUID()).then(async (outcome) => {
      if (!outcome.ok) {
        if (mounted.current) setRestart("failed")
        return
      }
      for (let attempt = 0; attempt < RESTART_READS; attempt += 1) {
        if (outcome.restarting) await wait(RESTART_READ_EVERY_MS)
        if (!mounted.current) return
        const again = await gateway.read()
        if (!mounted.current) return
        if (again.ok && !again.rows.some(waitsForRestart)) {
          if (latest.current.kind !== "save")
            setPhase({ kind: "ready", rows: again.rows })
          setRestart("idle")
          return
        }
        if (!outcome.restarting) break
      }
      setRestart("failed")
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
      <Group title="Mock agents" note={note}>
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
      <Group title="Mock agents" note={note}>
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
      {pending || restart !== "idle" ? (
        <Group>
          <ItemRow
            data-setting="launch-source-restart"
            label="Restart the gateway"
            detail={
              restart === "restarting"
                ? "Restarting"
                : restart === "failed"
                  ? "Couldn’t restart. Try again."
                  : "Starts each agent from its chosen program. Running turns stop."
            }
            control={
              <RowAction
                disabled={restart === "restarting"}
                data-action="apply-launch-sources"
                onClick={apply}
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
