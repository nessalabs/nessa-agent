import { useContext, useEffect, useRef, useState } from "react"
import {
  nativeHooksAgents,
  type NativeHooksAgentName,
  type NativeHooksChoice,
  type NativeHooksGateway,
} from "../adapters/native-hooks-gateway"
import { Group, ItemRow, Toggle } from "./settings-controls"
import { NativeHooksContext } from "./settings-wiring"

/**
 * Settings › Privacy & Permissions › Native hooks: whether the next process start
 * of each described agent whose own hooks a person may allow omits Nessa's
 * request to leave that harness's hooks off, one row each. With no gateway the
 * rows rest. Another client
 * can change the choice, so the rows read it again when the window regains
 * focus or becomes visible.
 */

/** Said once, under the group: the rows say only their state. */
const warning =
  "Hooks can approve or change tool calls without asking. Turn them off for projects you don’t trust."

type Phase =
  | { readonly kind: "absent" }
  | { readonly kind: "reading" }
  | { readonly kind: "unread" }
  | {
      readonly kind: "ready"
      readonly choice: NativeHooksChoice
      readonly unconfigured?: readonly NativeHooksAgentName[]
      readonly saving?: NativeHooksAgentName
      readonly failed?: NativeHooksAgentName
    }

type Request = { readonly kind: "read" } | { readonly kind: "save" }

export type NativeHooksPhase = Phase

export const hooksChoiceWords = { on: "On", off: "Off" } as const

interface Held {
  readonly gateway: NativeHooksGateway | undefined
  readonly phase: Phase
}

const restingPhase = (gateway: NativeHooksGateway | undefined): Phase =>
  gateway ? { kind: "reading" } : { kind: "absent" }

export function useNativeHooksChoice() {
  const gateway = useContext(NativeHooksContext)
  const [held, setHeld] = useState<Held>(() => ({
    gateway,
    phase: restingPhase(gateway),
  }))
  const phase = held.gateway === gateway ? held.phase : restingPhase(gateway)
  // A save owns admission through its reread, before React disables either
  // switch. Cleanup retires that owner before a replacement source reads.
  const latest = useRef<Request>({ kind: "read" })
  useEffect(() => {
    if (!gateway) return
    let current = true
    const setPhase = (next: Phase) => setHeld({ gateway, phase: next })
    const read = () => {
      if (latest.current.kind === "save") return
      const request: Request = { kind: "read" }
      latest.current = request
      void gateway.read().then((outcome) => {
        if (!current || request !== latest.current) return
        setPhase(
          outcome.ok
            ? {
                kind: "ready",
                choice: outcome.choice,
                unconfigured: outcome.unconfigured,
              }
            : { kind: "unread" },
        )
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
  const set = (agent: NativeHooksAgentName, enabled: boolean) => {
    if (!gateway || phase.kind !== "ready" || latest.current.kind === "save") return
    const setPhase = (next: Phase) => setHeld({ gateway, phase: next })
    const request: Request = { kind: "save" }
    latest.current = request
    const previous = phase.choice
    const unconfigured = phase.unconfigured
    setPhase({
      kind: "ready",
      choice: { ...previous, [agent]: enabled },
      unconfigured,
      saving: agent,
    })
    void gateway.set(agent, enabled, crypto.randomUUID()).then(async (outcome) => {
      if (request !== latest.current) return
      const again = await gateway.read()
      if (request !== latest.current) return
      latest.current = { kind: "read" }
      if (outcome.ok && outcome.agent === agent) {
        setPhase(
          again.ok
            ? { kind: "ready", choice: again.choice, unconfigured: again.unconfigured }
            : {
                kind: "ready",
                choice: { ...previous, [outcome.agent]: outcome.enabled },
                unconfigured,
              },
        )
        return
      }
      // A lost response may still have been applied. The read is what is in effect.
      setPhase(
        again.ok
          ? {
              kind: "ready",
              choice: again.choice,
              unconfigured: again.unconfigured,
              failed: agent,
            }
          : { kind: "unread" },
      )
    })
  }
  return { gateway, phase, set }
}

export function NativeHooksRows() {
  const { phase, set } = useNativeHooksChoice()
  return (
    <Group title="Native hooks" note={warning}>
      {nativeHooksAgents().map((agent) => (
        <HookRow
          key={agent.id}
          agent={agent.id}
          label={`${agent.name} hooks`}
          phase={phase}
          onChange={(enabled) => set(agent.id, enabled)}
        />
      ))}
    </Group>
  )
}

function HookRow({
  agent,
  label,
  phase,
  onChange,
}: {
  agent: NativeHooksAgentName
  label: string
  phase: Phase
  onChange: (enabled: boolean) => void
}) {
  const id = `${agent}-native-hooks`
  if (phase.kind !== "ready") {
    const detail =
      phase.kind === "absent"
        ? "Connect to Nessa to change this."
        : phase.kind === "reading"
          ? "Loading"
          : "Couldn’t read this"
    return <ItemRow data-setting={id} label={label} detail={detail} unavailable />
  }
  const failed = phase.failed === agent
  const configured = !phase.unconfigured?.includes(agent)
  // A word of state, only where there is one to say.
  const detail = failed ? "Couldn’t change this" : configured ? undefined : "Not set up"
  return (
    <ItemRow
      data-setting={id}
      label={label}
      detail={detail}
      control={
        <Toggle
          checked={phase.choice[agent] ?? false}
          disabled={phase.saving !== undefined}
          onChange={onChange}
        />
      }
    />
  )
}
