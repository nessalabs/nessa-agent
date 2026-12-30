import { useKeptClear } from "../../../ui/clear-places"
import { forProjectWords } from "../../model/project-words"
import { useEffect, useRef } from "react"
import { Button } from "@nessa-ui/react/button"
import { SpeakButton, useSpokenBox } from "../../../dictation"
import { DesktopIcon } from "../../../ui/icons"
import {
  fitRuleText,
  helperFor,
  reasonAsksPerWindow,
} from "../../model/decision-insights"
import { useInsights, useInsightsSource } from "./decision-ports"
import { composing } from "../../../ui/composing"

export interface PendingReason {
  readonly sessionId: string
  readonly askId: string
  readonly letter: string
  readonly projectId: string
  readonly projectName: string
}

let reasonsAsked = 0
let reasonsHandled: ReadonlySet<string> = new Set()

export function reasonHandled(item: string): boolean {
  return reasonsHandled.has(item)
}

export function markReasonHandled(item: string) {
  reasonsHandled = new Set(reasonsHandled).add(item)
}

function spendWhy(): boolean {
  if (reasonsAsked >= reasonAsksPerWindow) return false
  reasonsAsked += 1
  return true
}

export function resetReasonsAsked() {
  reasonsAsked = 0
  reasonsHandled = new Set()
}

export type ReasonStep =
  | {
      readonly kind: "why"
      readonly text: string
      readonly busy?: true
      readonly failed?: true
    }
  | {
      readonly kind: "offer"
      readonly text: string
      readonly busy?: true
      readonly failed?: true
    }
  | { readonly kind: "saved"; readonly rule: boolean }

export interface ReasonProgress {
  readonly step: ReasonStep
  readonly shown: boolean
}

export const reasonStart: ReasonProgress = {
  step: { kind: "why", text: "" },
  shown: false,
}

export function ReasonDock({
  pending,
  progress,
  onProgress,
  onDone,
}: {
  pending: PendingReason
  progress: ReasonProgress
  onProgress: (change: (was: ReasonProgress) => ReasonProgress) => void
  onDone: () => void
}) {
  const source = useInsightsSource()
  const { read } = useInsights(pending.projectId)
  const helper = read.insights ? helperFor(read.insights) : undefined
  const { step, shown } = progress
  const setStep = (next: ReasonStep) => onProgress((was) => ({ ...was, step: next }))
  const keptClear = useKeptClear()
  const field = useRef<HTMLInputElement>(null)
  const kind = step.kind
  const spoken = useSpokenBox({
    name: "a reason",
    about: pending.askId,
    text: step.kind === "why" ? step.text : "",
    onText: (text) => setStep({ kind: "why", text }),
    field,
    isOpen: shown && step.kind === "why",
    isSending: step.kind === "why" && step.busy === true,
  })
  useEffect(() => {
    if (kind !== "saved") return
    const timer = window.setTimeout(onDone, 1600)
    return () => window.clearTimeout(timer)
  }, [kind, onDone])
  useEffect(() => {
    if (shown && kind === "why") field.current?.focus()
  }, [shown, kind])
  const settled = read.state === "read" && helper !== undefined
  const wanted = helper?.askWhy === true
  const failed = read.state === "failed"
  useEffect(() => {
    if (failed && !shown) onDone()
  }, [failed, shown, onDone])
  useEffect(() => {
    if (!settled || shown) return
    if (wanted && spendWhy()) onProgress((was) => ({ ...was, shown: true }))
    else onDone()
  }, [settled, wanted, shown, onDone, onProgress])
  if (!source || !helper || !shown) return null

  const save = () => {
    if (step.kind !== "why" || step.busy || spoken.isLive) return
    const text = step.text.trim()
    if (!text) {
      onDone()
      return
    }
    setStep({ kind: "why", text, busy: true })
    void source.explain(pending.sessionId, pending.askId, text).then(
      (answer) => {
        if (answer === "saved") {
          const ruleText = fitRuleText(text)
          setStep(
            helper.ruleQuestions && ruleText
              ? { kind: "offer", text: ruleText }
              : { kind: "saved", rule: false },
          )
        } else if (answer === "late") {
          onDone()
        } else {
          setStep({ kind: "why", text, failed: true })
        }
      },
      () => setStep({ kind: "why", text, failed: true }),
    )
  }
  const makeRule = () => {
    if (step.kind !== "offer" || step.busy) return
    const text = fitRuleText(step.text)
    if (!text) {
      onDone()
      return
    }
    setStep({ kind: "offer", text, busy: true })
    void source
      .changeRule(pending.projectId, {
        kind: "confirm",
        text,
        from: { askId: pending.askId },
      })
      .then(
        (answer) =>
          setStep(
            answer === "done"
              ? { kind: "saved", rule: true }
              : { kind: "offer", text, failed: true },
          ),
        () => setStep({ kind: "offer", text, failed: true }),
      )
  }

  return (
    <div
      ref={keptClear}
      className="decision-pill-dock decisions-reason-dock"
      data-decisions-reason-step={step.kind}
    >
      {"failed" in step && step.failed ? (
        <span role="status" className="decisions-view-failure">
          That did not save. Try again.
        </span>
      ) : null}
      {step.kind === "why" ? (
        <div className="decision-pill" data-decision-pill="why">
          <input
            ref={field}
            className="decision-pill-input"
            aria-label={`Why ${pending.letter}`}
            placeholder={`Why ${pending.letter}? (optional, helps the decision helper learn)`}
            value={spoken.shown}
            readOnly={spoken.isLive}
            disabled={step.busy}
            data-decisions-why=""
            onChange={(event) => setStep({ kind: "why", text: event.target.value })}
            onKeyDown={(event) => {
              if (event.key === "Escape") {
                event.preventDefault()
                event.stopPropagation()
                onDone()
                return
              }
              if (event.key === "Enter" && !composing(event)) {
                event.preventDefault()
                save()
              }
            }}
          />
          <SpeakButton spoken={spoken} className="decision-pill-icon" />
          <Button
            size="icon-sm"
            className="decision-pill-send"
            aria-label="Save the reason"
            disabled={step.busy || spoken.isLive || !step.text.trim()}
            data-decisions-why-save=""
            onClick={save}
          >
            <DesktopIcon name="send" />
          </Button>
          <Button
            variant="plain"
            size="28"
            className="decision-pill-later"
            data-decisions-why-skip=""
            onClick={onDone}
          >
            Skip
          </Button>
        </div>
      ) : step.kind === "offer" ? (
        <div
          className="decision-pill decisions-rule-offer"
          data-decision-pill="rule-offer"
        >
          <span className="decisions-rule-offer-words">
            <span>
              Make it a rule for{" "}
              <b>{forProjectWords(pending.projectId, pending.projectName)}</b>?
            </span>
            <q className="decisions-rule-offer-quote">{step.text}</q>
          </span>
          <Button
            className="decisions-rule-make"
            disabled={step.busy}
            data-decisions-make-rule=""
            onClick={makeRule}
          >
            Make it a rule
          </Button>
          <Button
            variant="plain"
            size="28"
            className="decision-pill-later"
            disabled={step.busy}
            data-decisions-just-once=""
            onClick={() => setStep({ kind: "saved", rule: false })}
          >
            Just this once
          </Button>
        </div>
      ) : (
        <div className="decision-pill" data-decision-pill="saved">
          <span
            className="decision-pill-held"
            role="status"
            data-decisions-reason-saved=""
          >
            <DesktopIcon name="check" />
            <span>
              {step.rule ? (
                <>
                  Rule added to{" "}
                  <b>{forProjectWords(pending.projectId, pending.projectName)}</b>
                </>
              ) : (
                "Reason saved"
              )}
            </span>
          </span>
        </div>
      )}
    </div>
  )
}
