/**
 * MOCK: a voice call about one waiting decision, drawn from a fixed view so
 * the Decisions view and the chat's decision card can show where it sits.
 * Nothing here talks to a gateway. Without a provider nothing is drawn.
 */
import { createContext, useContext, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { AGENT_HUES, AGENT_ICON_TONE, AGENT_SEED } from "../../../conversation"
import { DesktopIcon } from "../../ui/icons"
import { IconButton } from "../../ui/icon-button"
import "./voice.css"
import "./decision-call.css"

export type DecisionCallPhase =
  "connecting" | "listening" | "reading" | "speaking" | "settled" | "dropped"

export interface DecisionCallLine {
  readonly who: "person" | "voice"
  readonly text: string
}

export interface DecisionCallView {
  readonly askId: string
  readonly phase: DecisionCallPhase
  readonly status: string
  readonly lines: readonly DecisionCallLine[]
  readonly microphoneOn: boolean
  readonly agent?: "claude" | "codex" | "opencode"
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

/** Talk, in the Decisions view's top bar: pressed while a call is about this decision. */
export function DecisionTalkButton({ askId }: { askId: string }) {
  const voice = useDecisionCall()
  if (!voice) return null
  const on = live(voice.call, askId)
  return (
    <Button
      variant="plain"
      size="28"
      className="decisions-view-text-button decision-talk"
      aria-pressed={on}
      data-decision-talk=""
      onClick={() => voice.talk(askId)}
    >
      <DesktopIcon name="voice" />
      {on ? "On a call" : "Talk it through"}
    </Button>
  )
}

/** Talk, on the chat's decision card, beside Decide. */
export function DecisionCardTalk({ askId }: { askId: string }) {
  const voice = useDecisionCall()
  if (!voice) return null
  return (
    <Button
      variant="plain"
      className="decision-card-talk"
      data-decision-card-talk=""
      onClick={() => voice.talk(askId)}
    >
      <DesktopIcon name="voice" />
      Talk it through
    </Button>
  )
}

/** Whether the voice put this choice in the answer. */
export function useChosenOnCall(askId: string): number | undefined {
  const call = useDecisionCall()?.call
  return call && call.askId === askId ? call.selected : undefined
}

/**
 * The call, floating at the foot of the decision page: the composer's call
 * tab, rounded all round since there is no composer under it here.
 */
export function DecisionCallDock({ askId }: { askId: string }) {
  const call = useDecisionCall()?.call
  const [open, setOpen] = useState(false)
  if (!call || call.askId !== askId) return null
  const ended = call.phase === "dropped"
  const lines = open ? call.lines : call.lines.slice(-3)
  return (
    <div
      className="decision-call-dock voice-dock"
      data-phase={call.phase}
      data-agent={call.agent ?? "none"}
    >
      {ended ? null : <div className="decision-call-glow" aria-hidden="true" />}
      <section
        className="voice-tab decision-call-tab"
        aria-label="Voice call about this decision"
        data-open={open && !ended ? "" : undefined}
        data-ended={ended ? "" : undefined}
      >
        <div className="voice-tab-head">
          <RandomAvatar
            seed={AGENT_SEED}
            hues={AGENT_HUES}
            tone={AGENT_ICON_TONE}
            ground="paper"
            className="voice-tab-avatar"
            aria-hidden="true"
          />
          <span className="voice-tab-status" role="status">
            {call.status}
          </span>
          {ended ? (
            <>
              <Button variant="tinted" shape="pill" size="26" className="voice-tab-fix">
                {call.fix ?? "Call again"}
              </Button>
              <IconButton
                icon="close"
                label="Dismiss"
                size="sm"
                shape="pill"
                tone="faint"
                className="voice-tab-close"
              />
            </>
          ) : (
            <>
              <IconButton
                icon={call.microphoneOn ? "microphone" : "microphoneOff"}
                label={call.microphoneOn ? "Mute microphone" : "Unmute microphone"}
                size="sm"
                shape="pill"
                className="voice-tab-switch"
                aria-pressed={!call.microphoneOn}
              />
              <IconButton
                icon={open ? "restore" : "maximize"}
                label={open ? "Hide transcript" : "Show transcript"}
                size="sm"
                shape="pill"
                className="voice-tab-switch"
                aria-expanded={open}
                data-decision-call-transcript=""
                onClick={() => setOpen(!open)}
              />
              <IconButton
                icon="close"
                label="End call"
                size="sm"
                shape="pill"
                className="voice-tab-end"
              />
            </>
          )}
        </div>
        {ended ? null : (
          <div className="voice-tab-words">
            {lines.length === 0 ? (
              <p className="voice-tab-hint">Ask anything about this decision.</p>
            ) : null}
            {lines.map((line, at) => (
              <p
                key={at}
                className="voice-tab-line"
                data-who={line.who}
                data-age={open ? undefined : Math.min(lines.length - 1 - at, 2)}
              >
                <span className="voice-tab-who">
                  {line.who === "person" ? "You" : "Nessa"}
                </span>
                <span className="voice-tab-said">{line.text}</span>
              </p>
            ))}
          </div>
        )}
      </section>
    </div>
  )
}
