import { createContext, useContext, type ReactNode } from "react"
import { IconButton } from "../../ui/icon-button"
import "./decision-call.css"

export type DecisionCallPhase =
  "connecting" | "listening" | "reading" | "speaking" | "settled" | "dropped"

export interface DecisionCallView {
  readonly askId: string
  readonly phase: DecisionCallPhase
  readonly status: string
  readonly agent?: string
  readonly selected?: number
  readonly fix?: string
}

interface DecisionCall {
  readonly call: DecisionCallView | undefined
  readonly talk: (askId: string) => void
}

const DecisionCallContext = createContext<DecisionCall | undefined>(undefined)

export function DecisionCallMock({
  call,
  onTalk,
  children,
}: {
  call?: DecisionCallView
  onTalk?: (askId: string) => void
  children: ReactNode
}) {
  return (
    <DecisionCallContext.Provider value={{ call, talk: onTalk ?? (() => {}) }}>
      {children}
    </DecisionCallContext.Provider>
  )
}

export function useDecisionCall(): DecisionCall | undefined {
  return useContext(DecisionCallContext)
}

const live = (call: DecisionCallView | undefined, askId: string) =>
  call !== undefined &&
  call.askId === askId &&
  call.phase !== "dropped" &&
  call.phase !== "settled"

function CallToggle({ askId, className }: { askId: string; className: string }) {
  const voice = useDecisionCall()
  if (!voice) return null
  const call = voice.call?.askId === askId ? voice.call : undefined
  const on = live(call, askId)
  const label = on
    ? `End call (${call?.status ?? ""})`
    : call?.phase === "dropped"
      ? `${call.status} ${call.fix ?? "Call again"}`
      : "Talk it through"
  return (
    <span
      className={`decision-call-toggle ${className}`}
      data-phase={call?.phase ?? "idle"}
      data-agent={call?.agent ?? "none"}
    >
      <IconButton
        icon="voice"
        label={label}
        size="md"
        shape="pill"
        aria-pressed={on}
        data-decision-talk=""
        onClick={() => voice.talk(askId)}
      />
      <span className="decision-call-status" role="status">
        {call?.status ?? ""}
      </span>
    </span>
  )
}

export function DecisionTalkButton({ askId }: { askId: string }) {
  return <CallToggle askId={askId} className="decision-talk" />
}

export function DecisionCardTalk({ askId }: { askId: string }) {
  return <CallToggle askId={askId} className="decision-card-talk" />
}

export function useChosenOnCall(askId: string): number | undefined {
  const call = useDecisionCall()?.call
  return call && call.askId === askId ? call.selected : undefined
}
