import { useId, useLayoutEffect, useRef, type KeyboardEvent, type ReactNode } from "react"
import { Check, ChevronLeft, ChevronRight } from "lucide-react"
import { fieldSettled, givenTo, type AskedField } from "../model/question-deck"
import { LoadingDock } from "./question-dock"
import type { QuestionAsks } from "./use-question-asks"
import { optionNamed, shownLetter } from "../model/option-letter"
import "./option-letter.css"
import "./question-dock.css"
import "./ask-card.css"

const EASE = "cubic-bezier(0.23, 1, 0.32, 1)"
const BEHIND = 2

export const ANSWER_HINT = "Type a letter or your own answer"

export function AskCard({
  asks,
  named,
  corner,
  gatewayAvailable,
  onEnd,
}: {
  asks: QuestionAsks
  named?: string
  corner?: ReactNode
  gatewayAvailable: boolean
  onEnd: () => void
}) {
  const { front, field, loading } = asks
  if (loading)
    return (
      <LoadingDock
        label={loading.message}
        failed={loading.failed}
        gatewayAvailable={gatewayAvailable}
        onTryAgain={() => {
          asks.tryAgain()
          onEnd()
        }}
      />
    )
  if (!front || !field) return null
  return (
    <AskedCard
      key={front.questionSetId}
      asks={asks}
      message={front.message}
      fields={front.questions}
      field={field}
      named={named}
      corner={corner}
      onEnd={onEnd}
    />
  )
}

function useGrowth() {
  const root = useRef<HTMLDivElement>(null)
  const height = useRef<number>(undefined)
  useLayoutEffect(() => {
    const drawn = root.current
    if (!drawn) return
    const before = height.current
    height.current = drawn.offsetHeight
    if (
      before === undefined ||
      before === height.current ||
      drawn.closest('[data-compositor="layout"]') ||
      matchMedia("(prefers-reduced-motion: reduce)").matches
    )
      return
    drawn.animate([{ height: `${before}px` }, { height: `${height.current}px` }], {
      duration: 220,
      easing: EASE,
    })
  })
  return root
}

function AskedCard({
  asks,
  message,
  fields,
  field,
  named,
  corner,
  onEnd,
}: {
  named: string | undefined
  corner: ReactNode
  asks: QuestionAsks
  message: string
  fields: readonly AskedField[]
  field: AskedField
  onEnd: () => void
}) {
  const id = useId()
  const root = useGrowth()
  const { deck, ready, pending, done, turn } = asks
  const several = fields.length > 1
  const settled = fieldSettled(deck, field)
  const behind = fields.length - 1 - deck.at
  const goOn = done ? "Send" : settled ? "Next" : undefined
  return (
    <>
      <Behind count={behind} onNext={(by) => turn({ kind: "move", by })} />
      <div
        ref={root}
        role="group"
        aria-labelledby={`${id}-title`}
        aria-busy={pending}
        className="question-dock ask-card"
        data-agent-question=""
      >
        <Face
          key={field.key}
          id={id}
          asks={asks}
          field={field}
          named={named}
          corner={corner}
          message={several && deck.at > 0 ? field.prompt : message}
          skip={several && field.required ? "Skip all" : "Skip"}
          onLeave={onEnd}
        />
        {several || (goOn && (field.multiSelect || !pending)) ? (
          <div className="question-dock-row">
            {several ? (
              <div className="ask-card-pager">
                <button
                  type="button"
                  aria-label="Previous question"
                  disabled={deck.at === 0}
                  onClick={() => turn({ kind: "move", by: -1 })}
                >
                  <ChevronLeft aria-hidden="true" />
                </button>
                <span role="status">
                  {deck.at + 1} of {fields.length}
                </span>
                <button
                  type="button"
                  aria-label="Next question"
                  disabled={deck.at === fields.length - 1}
                  onClick={() => turn({ kind: "move", by: 1 })}
                >
                  <ChevronRight aria-hidden="true" />
                </button>
              </div>
            ) : null}
            {goOn ? (
              <span className="question-dock-allow ask-card-send">
                <button
                  type="button"
                  aria-disabled={!ready}
                  onClick={() => turn({ kind: "enter" })}
                >
                  {goOn}
                </button>
              </span>
            ) : null}
          </div>
        ) : null}
      </div>
    </>
  )
}

function Behind({ count, onNext }: { count: number; onNext: (by: number) => void }) {
  return Array.from({ length: Math.min(count, BEHIND) }, (_, index) => (
    <div
      key={index}
      aria-hidden="true"
      className="ask-deck-behind"
      data-depth={index + 1}
      onClick={() => onNext(index + 1)}
    />
  ))
}

function Face({
  id,
  asks,
  field,
  named,
  corner,
  message,
  skip,
  onLeave,
}: {
  named: string | undefined
  corner: ReactNode
  id: string
  asks: QuestionAsks
  field: AskedField
  message: string
  skip: string
  onLeave: () => void
}) {
  const face = useRef<HTMLDivElement>(null)
  const { deck, ready, turn } = asks
  const { values, ownWords } = givenTo(deck, field)
  const leaving = useRef(onLeave)
  leaving.current = onLeave
  useLayoutEffect(() => {
    const drawn = face.current
    return () => {
      if (drawn?.contains(document.activeElement)) leaving.current()
    }
  }, [])
  const onKey = (event: KeyboardEvent, value: string) => {
    const lettered =
      event.metaKey || event.ctrlKey || event.altKey
        ? undefined
        : optionNamed(field.options, event.key)
    if (lettered) {
      event.preventDefault()
      if (!event.repeat) turn({ kind: "pick", value: lettered.value })
      return
    }
    if (event.key !== "Enter" && !(event.key === " " && event.repeat)) return
    event.preventDefault()
    if (event.key === "Enter" && !event.repeat) turn({ kind: "enter", focused: value })
  }
  const lines = [
    ...(message === field.prompt ? [] : [message]),
    ...(field.multiSelect ? ["Pick as many as you like"] : []),
    ...(field.required && ownWords && values.length === 0 ? ["Pick one as well"] : []),
  ]
  return (
    <div ref={face} className="ask-card-face" data-step={deck.step}>
      <div className="question-dock-head">
        <p id={`${id}-title`} className="question-dock-title" role="status">
          {field.prompt}
        </p>
        {corner}
        {asks.skips ? (
          <button
            type="button"
            className="ask-card-skip"
            aria-disabled={!ready}
            onClick={() => turn({ kind: "skip" })}
          >
            {skip}
          </button>
        ) : null}
      </div>
      {lines.map((line) => (
        <p key={line} className="question-dock-detail">
          {line}
        </p>
      ))}
      <div className="question-dock-body ask-card-options">
        {field.options.map((option, index) => (
          <button
            key={option.value}
            type="button"
            className="ask-card-option"
            aria-pressed={values.includes(option.value)}
            aria-disabled={!ready}
            data-named={named === option.value || undefined}
            onKeyDown={(event) => onKey(event, option.value)}
            onClick={(event) => {
              turn({ kind: "pick", value: option.value })
              if (event.detail > 0) onLeave()
            }}
          >
            <kbd className="option-letter">{shownLetter(field.options, index)}</kbd>
            <span>
              <b>{option.label}</b>
              {asks.recommended === option.value ? (
                <>
                  {" "}
                  <em>Recommended</em>
                </>
              ) : null}
              {option.description ? <small>{option.description}</small> : null}
            </span>
            <Check aria-hidden="true" />
          </button>
        ))}
      </div>
      {asks.failure ? (
        <p role="alert" className="question-dock-detail ask-card-failure">
          {asks.failure}
        </p>
      ) : null}
      {ownWords ? (
        <div className="ask-card-words">
          <p>You wrote: {ownWords}</p>
          <button type="button" aria-disabled={!ready} onClick={asks.editWords}>
            Edit
          </button>
        </div>
      ) : null}
    </div>
  )
}
