import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { DesktopIcon } from "../../../ui/icons"
import type {
  ChangeAnswer,
  HelperAnswer,
  HelperReturn,
} from "../../model/decision-insights"
import { useHelperQueue, useInsightsSource } from "./decision-ports"

export function ScreeningLine() {
  const { screening } = useHelperQueue()
  if (screening <= 0) return null
  return (
    <p
      className="decisions-view-screening"
      role="status"
      data-decisions-screening={screening}
    >
      <span className="decisions-view-screening-dot" aria-hidden="true" />
      The helper is reading {screening === 1 ? "1 new ask" : `${screening} new asks`}
    </p>
  )
}

export function HelperRows() {
  const queue = useHelperQueue()
  if (!queue.answered.length && !queue.returned.length) return null
  return (
    <div
      className="decisions-view-list decisions-view-helper"
      data-decisions-helper-rows=""
    >
      {queue.answered.length ? (
        <>
          <p className="decisions-view-list-label">Decided for you</p>
          {queue.answered.map((each) => (
            <AnsweredRow key={each.askId} answer={each} />
          ))}
        </>
      ) : null}
      {queue.returned.length ? (
        <>
          <p className="decisions-view-list-label">Sent back by the helper</p>
          {queue.returned.map((each) => (
            <ReturnedRow key={each.askId} returned={each} />
          ))}
        </>
      ) : null}
    </div>
  )
}

const failureWords: Readonly<Record<Exclude<ChangeAnswer, "sent">, string>> = {
  gone: "The agent has moved on; it is no longer waiting.",
  refused: "That is not yours to change.",
  unavailable: "That did not send. Try again.",
}

function AnsweredRow({ answer }: { answer: HelperAnswer }) {
  const source = useInsightsSource()
  const [changing, setChanging] = useState(false)
  const [words, setWords] = useState("")
  const [busy, setBusy] = useState(false)
  const [failed, setFailed] = useState<Exclude<ChangeAnswer, "sent">>()
  if (!source) return null
  const send = () => {
    const text = words.trim()
    if (!text || busy) return
    setBusy(true)
    setFailed(undefined)
    source.changeAnswer(answer.sessionId, answer.askId, text).then(
      (result) => {
        setBusy(false)
        if (result === "sent") setChanging(false)
        else setFailed(result)
      },
      () => {
        setBusy(false)
        setFailed("unavailable")
      },
    )
  }
  return (
    <div
      className="decisions-view-row decisions-view-helper-row"
      data-decisions-helper-answered={answer.askId}
    >
      <span className="decisions-view-row-text">
        <span className="decisions-view-row-q">{answer.question}</span>
        <span className="decisions-view-row-sub">
          <b>{answer.answer}</b> · {answer.why}
        </span>
        {changing ? null : (
          <Button
            variant="plain"
            size="24"
            className="decisions-view-row-action"
            aria-label={`Change: ${answer.question}`}
            data-decisions-helper-change={answer.askId}
            onClick={() => setChanging(true)}
          >
            Change
          </Button>
        )}
        {changing ? (
          <form
            className="decisions-view-change"
            onSubmit={(event) => {
              event.preventDefault()
              send()
            }}
          >
            <Input
              className="decisions-view-change-input"
              aria-label={`Change of plan for: ${answer.question}`}
              placeholder="Change of plan…"
              autoFocus
              value={words}
              disabled={busy}
              data-decisions-change-input=""
              onChange={(event) => setWords(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === "Escape") {
                  event.preventDefault()
                  event.stopPropagation()
                  setChanging(false)
                }
              }}
            />
            <Button
              type="submit"
              size="icon-sm"
              className="decisions-view-change-send"
              aria-label="Send the change"
              disabled={busy || !words.trim()}
            >
              <DesktopIcon name="send" />
            </Button>
          </form>
        ) : null}
        {failed ? (
          <span className="decisions-view-row-sub" role="status">
            {failureWords[failed]}
          </span>
        ) : null}
      </span>
    </div>
  )
}

function ReturnedRow({ returned }: { returned: HelperReturn }) {
  const source = useInsightsSource()
  const [busy, setBusy] = useState(false)
  const [failed, setFailed] = useState<Exclude<ChangeAnswer, "sent">>()
  if (!source) return null
  const show = () => {
    setBusy(true)
    setFailed(undefined)
    source.showAnyway(returned.sessionId, returned.askId).then(
      (result) => {
        setBusy(false)
        if (result !== "sent") setFailed(result)
      },
      () => {
        setBusy(false)
        setFailed("unavailable")
      },
    )
  }
  return (
    <div
      className="decisions-view-row decisions-view-helper-row"
      data-decisions-helper-returned={returned.askId}
    >
      <span className="decisions-view-row-text">
        <span className="decisions-view-row-q">{returned.question}</span>
        <span className="decisions-view-row-sub">{returned.why}</span>
        <Button
          variant="plain"
          size="24"
          className="decisions-view-row-action"
          disabled={busy}
          aria-label={`Show me anyway: ${returned.question}`}
          data-decisions-helper-show={returned.askId}
          onClick={show}
        >
          Show me anyway
        </Button>
        {failed ? (
          <span className="decisions-view-row-sub" role="status">
            {failureWords[failed]}
          </span>
        ) : null}
      </span>
    </div>
  )
}
