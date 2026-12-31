import { useId, useLayoutEffect, useRef, type KeyboardEvent, type ReactNode } from "react"
import { ChevronDown } from "lucide-react"
import type { AskFact } from "../model/permission-words"
import { shownCommand, spoken, type Said } from "../model/said"
import { Saying } from "./saying"
import "./question-dock.css"

export interface DockChoice {
  readonly key: string
  readonly label: Said
  readonly choose: () => void
}

const showLast = (choices: HTMLDivElement | null) => {
  const body = choices?.parentElement
  if (body) body.scrollTop = body.scrollHeight
}

const showFirst = (details: HTMLDListElement | null) => {
  const body = details?.parentElement
  if (body) body.scrollTop = 0
}

const pressedOnce = (event: KeyboardEvent) => {
  if (event.repeat && (event.key === "Enter" || event.key === " ")) event.preventDefault()
}

export function QuestionDock({
  title,
  detail,
  command,
  facts,
  corner,
  open,
  onToggleOpen,
  choices,
  choicesOpen,
  onToggleChoices,
  covers,
  ready,
  allowReady = ready,
  pending,
  risky = false,
  onAllow,
  onDeny,
  onEnd,
  children,
}: {
  title: Said
  detail?: Said | undefined
  command?: string | undefined
  facts: readonly AskFact[]
  corner?: string | undefined
  open: boolean
  onToggleOpen: () => void
  choices: readonly DockChoice[]
  choicesOpen: boolean
  onToggleChoices: () => void
  covers?: ReactNode
  ready: boolean
  allowReady?: boolean
  pending: boolean
  risky?: boolean
  onAllow?: (() => void) | undefined
  onDeny: () => void
  onEnd?: (() => void) | undefined
  children?: ReactNode
}) {
  const id = useId()
  const root = useRef<HTMLDivElement>(null)
  const ending = useRef(onEnd)
  ending.current = onEnd
  useLayoutEffect(() => {
    const drawn = root.current
    return () => {
      if (drawn?.contains(document.activeElement)) ending.current?.()
    }
  }, [])
  const press = (act: () => void) => () => {
    if (ready) act()
  }
  return (
    <div
      ref={root}
      role="group"
      aria-labelledby={`${id}-title`}
      aria-busy={pending}
      className="question-dock"
      data-risky={risky || undefined}
      onKeyDown={pressedOnce}
    >
      <div className="question-dock-head">
        <p id={`${id}-title`} className="question-dock-title" role="status">
          <Saying said={title} />
        </p>
        {corner ? <span className="question-dock-corner">{corner}</span> : null}
      </div>
      {detail ? (
        <p className="question-dock-detail">
          <Saying said={detail} />
        </p>
      ) : null}
      <div className="question-dock-body">
        {command === undefined ? null : (
          <pre className="question-dock-command" tabIndex={0} aria-label="Command">
            {shownCommand(command)}
          </pre>
        )}
        {children}
        {open && facts.length > 0 ? (
          <dl
            ref={showFirst}
            id={`${id}-facts`}
            className="question-dock-facts"
            aria-label="Details"
            tabIndex={0}
          >
            {facts.map((fact, index) => (
              <div key={index}>
                <dt>{shownCommand(fact.name)}</dt>
                <dd>{shownCommand(fact.value)}</dd>
              </div>
            ))}
          </dl>
        ) : null}
        {choicesOpen && choices.length > 0 ? (
          <div
            ref={showLast}
            id={`${id}-choices`}
            role="group"
            aria-label="More choices"
            className="question-dock-choices"
          >
            {covers}
            {choices.map((choice) => (
              <button
                key={choice.key}
                type="button"
                aria-disabled={!ready}
                onClick={press(() => {
                  choice.choose()
                  onEnd?.()
                })}
              >
                <Saying said={choice.label} />
              </button>
            ))}
          </div>
        ) : null}
      </div>
      <div className="question-dock-row">
        {facts.length > 0 ? (
          <button
            type="button"
            className="question-dock-more"
            aria-expanded={open}
            aria-controls={open ? `${id}-facts` : undefined}
            onClick={onToggleOpen}
          >
            {open ? "Hide" : "Details"}
          </button>
        ) : null}
        <button
          type="button"
          className="question-dock-deny"
          aria-disabled={!ready}
          onClick={press(onDeny)}
        >
          Not now
        </button>
        {onAllow || choices.length > 0 ? (
          <span className="question-dock-allow">
            {onAllow ? (
              <button
                type="button"
                aria-label={`Allow: ${spoken(title)}`}
                aria-disabled={!allowReady}
                onClick={() => {
                  if (allowReady) onAllow()
                }}
              >
                Allow
              </button>
            ) : null}
            {choices.length > 0 ? (
              <button
                type="button"
                className="question-dock-chevron"
                aria-label="More choices"
                aria-expanded={choicesOpen}
                aria-controls={choicesOpen ? `${id}-choices` : undefined}
                onClick={onToggleChoices}
              >
                <ChevronDown aria-hidden="true" />
              </button>
            ) : null}
          </span>
        ) : null}
      </div>
    </div>
  )
}

export function LoadingDock({
  label,
  failed,
  gatewayAvailable,
  onTryAgain,
}: {
  label: string
  failed: boolean
  gatewayAvailable: boolean
  onTryAgain: () => void
}) {
  return (
    <div className="question-dock" role="group" aria-label={label}>
      <div className="question-dock-head">
        <p className="question-dock-title" role="status">
          {failed ? "Couldn’t load this question" : "Loading this question"}
        </p>
      </div>
      <div className="question-dock-row">
        {failed ? (
          <button
            type="button"
            className="question-dock-deny"
            disabled={!gatewayAvailable}
            onClick={onTryAgain}
          >
            Try again
          </button>
        ) : null}
      </div>
    </div>
  )
}
