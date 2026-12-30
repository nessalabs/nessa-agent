import { useKeptClear } from "../../../ui/clear-places"
import { useEffect, useRef, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Kbd } from "@nessa-ui/react/kbd"
import { SpeakButton, useSpokenBox } from "../../../dictation"
import { DesktopIcon } from "../../../ui/icons"
import type { WaitingDecision } from "../../model/waiting-decisions"
import type { ViewerDraft } from "../../model/decisions-viewer"
import type { OwnerAsk } from "../../model/workspace-index"
import { composing } from "../../../ui/composing"

export function optionLetter(index: number): string {
  return String.fromCharCode(65 + index)
}

export type PillMode =
  | { readonly kind: "choose" }
  | { readonly kind: "own"; readonly text: string }
  | {
      readonly kind: "note"
      readonly letter: string
      readonly label: string
      readonly text: string
      readonly needs?: "folder"
    }
  | { readonly kind: "rethink"; readonly text: string }
  | { readonly kind: "held"; readonly words: string; readonly back?: true }
  | { readonly kind: "decided"; readonly words: string; readonly busy: boolean }

export function draftMode(ask: OwnerAsk, draft: ViewerDraft | undefined): PillMode {
  if (draft && "own" in draft)
    return { kind: draft.rethink ? "rethink" : "own", text: draft.own }
  if (!draft || !("choice" in draft) || !draft.noting) return { kind: "choose" }
  const choice = ask.choices[draft.choice]
  return {
    kind: "note",
    letter: optionLetter(draft.choice),
    label: choice?.label ?? "",
    text: draft.note ?? "",
    ...(choice?.picks ? { needs: "folder" as const } : {}),
  }
}

export function DecisionPill({
  decision,
  folded = false,
  isSending,
  onUnfold,
  mode,
  go,
  goDisabled,
  picked,
  multiple,
  ownAllowed,
  rethinkAllowed,
  noteAllowed = rethinkAllowed,
  staleRule = false,
  onGo,
  onPick,
  onOwn,
  onOwnText,
  onRethink,
  onUndo,
  onChange,
  onLater,
  status,
}: {
  decision: WaitingDecision
  folded?: boolean
  isSending: boolean
  onUnfold?: () => void
  mode: PillMode
  go: ReactNode
  goDisabled: boolean
  picked: readonly number[]
  multiple: boolean
  ownAllowed: boolean
  rethinkAllowed: boolean
  noteAllowed?: boolean
  staleRule?: boolean
  onGo: () => void
  onPick: (index: number) => void
  onOwn: (open: boolean) => void
  onOwnText: (text: string) => void
  onRethink: () => void
  onUndo: () => void
  onChange: () => void
  onLater: () => void
  status: ReactNode
}) {
  const ownField = useRef<HTMLInputElement>(null)
  const pillRef = useRef<HTMLDivElement>(null)
  const focusOnUnfold = useRef(false)
  useEffect(() => {
    if (folded || !focusOnUnfold.current) return
    focusOnUnfold.current = false
    pillRef.current?.querySelector<HTMLButtonElement>("button:not(:disabled)")?.focus()
  }, [folded])
  const field =
    mode.kind === "own" || mode.kind === "note" || mode.kind === "rethink"
      ? mode
      : undefined
  const typing = field?.kind
  const needs = field?.kind === "note" ? field.needs : undefined
  useEffect(() => {
    const box = ownField.current
    if (!typing || !box) return
    box.focus()
    if (needs) box.scrollLeft = box.scrollWidth
  }, [typing, needs])
  const spoken = useSpokenBox({
    name: field?.kind === "note" ? "a note" : "an answer",
    about: [
      decision.sessionId,
      decision.item,
      field?.kind,
      field?.kind === "note" ? field.letter : "",
    ].join(":"),
    text: field?.text ?? "",
    onText: onOwnText,
    field: ownField,
    isOpen: field !== undefined && !needs && !folded,
    isSending,
  })
  const keptClear = useKeptClear()
  const { ask } = decision
  const fieldWords =
    field?.kind === "note"
      ? {
          label: field.needs ? "Folder" : `Note for ${field.letter}`,
          placeholder: field.needs
            ? "The folder's path"
            : `Add a note to ${field.letter} (optional)`,
          send: `Send ${field.label}`,
          back: "Back to the options, keeping the pick",
        }
      : field?.kind === "rethink"
        ? {
            label: "What is wrong with the question",
            placeholder: "What is wrong with the question?",
            send: "Send it back",
            back: "Back to the options",
          }
        : {
            label: "Your answer",
            placeholder: `Tell ${decision.agent} what to do instead`,
            send: "Send your answer",
            back: "Back to the options",
          }

  const offerRethink = staleRule && rethinkAllowed && picked.length === 0

  return (
    <div ref={keptClear} className="decision-pill-dock" data-folded={folded || undefined}>
      {offerRethink && mode.kind === "choose" ? (
        <span
          className="decisions-view-failure"
          role="status"
          data-decisions-stale-rule=""
        >
          Rule changed since this was asked
        </span>
      ) : null}
      {status}
      {folded ? (
        <Button
          className="decision-pill-unfold"
          aria-label="Decide: show the options"
          data-decisions-unfold=""
          onClick={(event) => {
            focusOnUnfold.current = event.detail === 0
            onUnfold?.()
          }}
        >
          Decide
          <DesktopIcon name="chevronUp" />
        </Button>
      ) : null}
      <div
        ref={pillRef}
        className="decision-pill"
        data-decision-pill={mode.kind}
        inert={folded || undefined}
        aria-hidden={folded || undefined}
      >
        {mode.kind === "held" ? (
          <HeldParts words={mode.words} back={mode.back === true} onUndo={onUndo} />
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
        ) : field ? (
          <>
            {field.kind === "note" ? (
              <span className="decision-pill-chip" data-decisions-noting={field.letter}>
                <span className="decision-pill-chip-key" aria-hidden="true">
                  {field.letter}
                </span>
                <span className="decision-pill-chip-label">{field.label}</span>
              </span>
            ) : null}
            <input
              ref={ownField}
              className="decision-pill-input"
              aria-label={fieldWords.label}
              placeholder={fieldWords.placeholder}
              title={needs && field.text ? field.text : undefined}
              value={spoken.shown}
              readOnly={spoken.isLive}
              data-decisions-own={field.kind}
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
                  !composing(event)
                ) {
                  event.preventDefault()
                  onGo()
                }
              }}
            />
            <SpeakButton spoken={spoken} className="decision-pill-icon" />
            <Button
              size="icon-sm"
              className="decision-pill-send"
              aria-label={fieldWords.send}
              disabled={goDisabled || spoken.isLive}
              data-decisions-send=""
              onClick={onGo}
            >
              <DesktopIcon name="send" />
            </Button>
            <Button
              variant="plain"
              size="icon-sm"
              className="decision-pill-icon"
              aria-label={fieldWords.back}
              onClick={() => onOwn(false)}
            >
              <DesktopIcon name="close" />
            </Button>
          </>
        ) : (
          <>
            {offerRethink ? (
              <Button
                className="decision-pill-go"
                data-decisions-rethink-primary=""
                onClick={onRethink}
              >
                <span className="decision-pill-go-words">Rethink</span>
                <Kbd aria-hidden="true">R</Kbd>
              </Button>
            ) : (
              <Button
                className="decision-pill-go"
                disabled={goDisabled}
                data-decisions-send=""
                onClick={onGo}
              >
                <span className="decision-pill-go-words">{go}</span>
                <DesktopIcon name="enter" />
              </Button>
            )}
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
                  aria-label={`${optionLetter(at)}: ${choice.label}${noteAllowed ? ", add a note" : ""}`}
                  title={choice.label}
                  data-decisions-choice={choice.label}
                  data-suggested={
                    !offerRethink && picked.length === 0 && at === ask.recommended
                      ? ""
                      : undefined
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
                <DesktopIcon name="edit" />
              </Button>
            ) : null}
            {rethinkAllowed ? (
              <Button
                variant="plain"
                size="icon-sm"
                className="decision-pill-icon"
                aria-label="Rethink: the question is wrong (R)"
                title="Rethink: the question is wrong (R)"
                data-decisions-rethink=""
                onClick={onRethink}
              >
                <DesktopIcon name="rethink" />
              </Button>
            ) : null}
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

export function HeldParts({
  words,
  back,
  onUndo,
}: {
  words: string
  back: boolean
  onUndo: () => void
}) {
  return (
    <>
      <span className="decision-pill-held" role="status" data-decisions-held="">
        <span>
          {back ? "Sending back" : "Sending"} <b>{words}</b>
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
  )
}

export function HeldPill({
  words,
  back,
  onUndo,
}: {
  words: string
  back: boolean
  onUndo: () => void
}) {
  return (
    <div className="decision-pill-dock" data-decisions-held-elsewhere="">
      <div className="decision-pill" data-decision-pill="held">
        <HeldParts words={words} back={back} onUndo={onUndo} />
      </div>
    </div>
  )
}
