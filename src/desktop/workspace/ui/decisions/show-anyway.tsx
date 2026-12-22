import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import {
  canRetryShowAnyway,
  showAnywayWords,
  type ShowAnywayAnswer,
} from "../../model/decision-insights"
import { useInsightsSource } from "./decision-ports"

export interface ShowAnyway {
  readonly busy: boolean
  readonly answer: ShowAnywayAnswer | undefined
  readonly show: () => void
}

export function useShowAnyway(
  sessionId: string | undefined,
  askId: string,
  onShown?: (reopened: string) => void,
): ShowAnyway {
  const source = useInsightsSource()
  const [busy, setBusy] = useState(false)
  const [answer, setAnswer] = useState<ShowAnywayAnswer>()
  const show = () => {
    if (!source || sessionId === undefined || busy || !canRetryShowAnyway(answer)) return
    setBusy(true)
    setAnswer(undefined)
    source.showAnyway(sessionId, askId).then(
      (result) => {
        setBusy(false)
        setAnswer(result.answer)
        if (result.answer === "shown") onShown?.(result.askId)
      },
      (error: unknown) => {
        console.error("Showing a returned question again failed", error)
        setBusy(false)
        setAnswer("unavailable")
      },
    )
  }
  return { busy, answer, show }
}

export function ShowAnywayButton({
  control,
  question,
  className,
  ...data
}: {
  control: ShowAnyway
  question: string
  className?: string
  "data-decisions-helper-show"?: string
  "data-decisions-recent-show-anyway"?: string
  "data-decision-show-anyway"?: string
}) {
  const label = control.answer === "unavailable" ? "Try again" : "Show me anyway"
  return (
    <Button
      variant="plain"
      size="24"
      className={className}
      disabled={control.busy || !canRetryShowAnyway(control.answer)}
      aria-label={`${label}: ${question}`}
      onClick={control.show}
      {...data}
    >
      {label}
    </Button>
  )
}

export function ShowAnywayStatus({
  control,
  className,
}: {
  control: ShowAnyway
  className: string
}) {
  if (control.answer === undefined) return null
  return (
    <span
      className={className}
      role="status"
      tabIndex={-1}
      data-show-anyway-answer={control.answer}
    >
      {showAnywayWords[control.answer]}
    </span>
  )
}
