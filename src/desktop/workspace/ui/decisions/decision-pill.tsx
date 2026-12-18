import { useEffect, useRef, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Kbd } from "@nessa-ui/react/kbd"
import { DesktopIcon } from "../../../ui/icons"
import { DecisionTalkButton } from "../../../voice/ui/decision-call"
import type { WaitingDecision } from "../../model/waiting-decisions"

export function optionLetter(index: number): string {
  return String.fromCharCode(65 + index)
}

export type PillMode =
  | { readonly kind: "choose" }
  | { readonly kind: "own"; readonly text: string }
  | { readonly kind: "held"; readonly words: string }
  | { readonly kind: "decided"; readonly words: string; readonly busy: boolean }

export function DecisionPill({
  decision,
  mode,
  go,
  goDisabled,
  picked,
  multiple,
  ownAllowed,
  onGo,
  onPick,
  onOwn,
  onOwnText,
  onUndo,
  onChange,
  onLater,
  status,
}: {
  decision: WaitingDecision
  mode: PillMode
  go: ReactNode
  goDisabled: boolean
  picked: readonly number[]
  multiple: boolean
  ownAllowed: boolean
  onGo: () => void
  onPick: (index: number) => void
  onOwn: (open: boolean) => void
  onOwnText: (text: string) => void
  onUndo: () => void
  onChange: () => void
  onLater: () => void
  status: ReactNode
}) {
  const ownField = useRef<HTMLInputElement>(null)
  const own = mode.kind === "own"
  useEffect(() => {
    if (own) ownField.current?.focus()
  }, [own])
  const { ask } = decision

  return (
    <div className="decision-pill-dock">
      {status}
      <div className="decision-pill" data-decision-pill={mode.kind}>
        {mode.kind === "held" ? (
          <>
            <span className="decision-pill-held" role="status" data-decisions-held="">
              <span>
                Sending <b>{mode.words}</b>
              </span>
            </span>
            <Button
              variant="plain"
              size="28"
              className="decision-pill-undo"
              data-decisions-undo=""
              onClick={onUndo}
            >
              Undo
            </Button>
          </>
        ) : mode.kind === "decided" ? (
          <>
            <span className="decision-pill-held" data-decisions-decided="">
              <span>
                You decided <b>{mode.words}</b>
              </span>
              {mode.busy ? <span className="decision-pill-quiet">Sending</span> : null}
            </span>
            <Button
              variant="plain"
              size="28"
              className="decision-pill-undo"
              disabled={mode.busy}
              data-decisions-change=""
              onClick={onChange}
            >
              Change
            </Button>
          </>
        ) : own ? (
          <>
            <input
              ref={ownField}
              className="decision-pill-input"
              aria-label="Your answer"
              placeholder={`Tell ${decision.agent} what to do instead`}
              value={mode.text}
              data-decisions-own=""
              onChange={(event) => onOwnText(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Escape") {
                  event.preventDefault()
                  event.stopPropagation()
                  onOwn(false)
                  return
                }
                if (
                  event.key === "Enter" &&
                  !event.metaKey &&
                  !event.ctrlKey &&
                  !event.nativeEvent.isComposing
                ) {
                  event.preventDefault()
                  onGo()
                }
              }}
            />
            <Button
              size="icon-sm"
              className="decision-pill-send"
              aria-label="Send your answer"
              disabled={goDisabled}
              data-decisions-send=""
              onClick={onGo}
            >
              <DesktopIcon name="send" />
            </Button>
            <Button
              variant="plain"
              size="icon-sm"
              className="decision-pill-icon"
              aria-label="Back to the options"
              onClick={() => onOwn(false)}
            >
              <DesktopIcon name="close" />
            </Button>
          </>
        ) : (
          <>
            <Button
              className="decision-pill-go"
              disabled={goDisabled}
              data-decisions-send=""
              onClick={onGo}
            >
              <span className="decision-pill-go-words">{go}</span>
              <Kbd aria-hidden="true">↵</Kbd>
            </Button>
            <div
              className="decision-pill-letters"
              role={multiple ? "group" : "radiogroup"}
              aria-label="Options"
            >
              {ask.choices.map((choice, at) => (
                <Button
                  key={`${at}-${choice.label}`}
                  variant="plain"
                  size="28"
                  role={multiple ? "checkbox" : "radio"}
                  className="decision-pill-letter"
                  aria-checked={picked.includes(at)}
                  aria-label={`${optionLetter(at)}: ${choice.label}`}
                  title={choice.label}
                  data-decisions-choice={choice.label}
                  data-suggested={
                    picked.length === 0 && at === ask.recommended ? "" : undefined
                  }
                  onClick={() => onPick(at)}
                >
                  {optionLetter(at)}
                </Button>
              ))}
            </div>
            <span className="decision-pill-sep" aria-hidden="true" />
            {ownAllowed ? (
              <Button
                variant="plain"
                size="icon-sm"
                className="decision-pill-icon"
                aria-label="Type your own answer (T)"
                data-decisions-choice-own=""
                onClick={() => onOwn(true)}
              >
                <DesktopIcon name="ownWords" />
              </Button>
            ) : null}
            {decision.page ? null : (
              <DecisionTalkButton sessionId={decision.sessionId} askId={ask.askId} />
            )}
            <Button
              variant="plain"
              size="28"
              className="decision-pill-later"
              data-decisions-later=""
              onClick={onLater}
            >
              Later
            </Button>
          </>
        )}
      </div>
    </div>
  )
}
