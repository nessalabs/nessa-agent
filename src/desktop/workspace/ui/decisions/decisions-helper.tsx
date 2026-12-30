import { useEffect, useEffectEvent, useRef, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { SpeakButton, useSpokenBox } from "../../../dictation"
import { DesktopIcon } from "../../../ui/icons"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectWaitingDecisions } from "../../adapters/store/selectors"
import { sentBackByHelper } from "../../model/decisions"
import {
  showAnywayWords,
  type HelperAnswer,
  type HelperReturn,
} from "../../model/decision-insights"
import { useHelperQueue, useInsightsSource } from "./decision-ports"
import { changeOfPlan } from "../../model/follow-up"
import { useFollowUp, type FollowUp } from "../chrome/follow-up"
import { nearest, useRemovalFocus, type RemovalFocus } from "./removal-focus"
import { ShowAnywayButton, ShowAnywayStatus, useShowAnyway } from "./show-anyway"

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
  const source = useInsightsSource()
  const waiting = useWorkspaceSelector(selectWaitingDecisions)
  const [back, setBack] = useState<{ readonly from: string; readonly askId: string }>()
  const shownAgain =
    back !== undefined &&
    !queue.returned.some((each) => each.askId === back.from) &&
    waiting.some((each) => each.ask.askId === back.askId)
  const [changed, setChanged] = useState<string>()
  const answeredFocus = useRemovalFocus(
    queue.answered.map((each) => each.askId),
    (at) =>
      nearest("[data-decisions-helper-change]", at) ?? nearest("[data-decisions-row]", 0),
  )
  const changeSent =
    changed !== undefined && !queue.answered.some((each) => each.askId === changed)
  const focus = useRemovalFocus(
    queue.returned.map((each) => each.askId),
    (at) =>
      nearest("[data-decisions-helper-show]", at) ?? nearest("[data-decisions-row]", 0),
  )
  const listed = queue.answered.length + queue.returned.length
  if (!listed && !queue.failed && !shownAgain && !changeSent) return null
  return (
    <div
      className="decisions-view-list decisions-view-helper"
      data-decisions-helper-rows=""
    >
      {queue.answered.length ? (
        <>
          <p className="decisions-view-list-label">Decided for you</p>
          {queue.answered.map((each) => (
            <AnsweredRow
              key={`${each.sessionId} ${each.askId}`}
              answer={each}
              focus={answeredFocus(each.askId)}
              onSent={() => setChanged(each.askId)}
            />
          ))}
        </>
      ) : null}
      {changeSent ? (
        <p
          className="decisions-view-helper-note"
          role="status"
          data-decisions-helper-changed=""
        >
          Your change is with the agent.
        </p>
      ) : null}
      {queue.returned.length ? (
        <>
          <p className="decisions-view-list-label">{sentBackByHelper}</p>
          {queue.returned.map((each) => (
            <ReturnedRow
              key={`${each.sessionId} ${each.askId}`}
              returned={each}
              focus={focus(each.askId)}
              onShown={(askId) => setBack({ from: each.askId, askId })}
            />
          ))}
        </>
      ) : null}
      {shownAgain ? (
        <p
          className="decisions-view-helper-note"
          role="status"
          data-decisions-helper-back=""
        >
          {showAnywayWords.shown}
        </p>
      ) : null}
      {queue.truncated && listed ? (
        <p className="decisions-view-helper-note" data-decisions-helper-truncated="">
          Showing the latest {listed}.
        </p>
      ) : null}
      {queue.failed ? (
        <p
          className="decisions-view-helper-note"
          role="status"
          data-decisions-helper-failed=""
        >
          Could not read what the helper is doing.{" "}
          <Button variant="plain" size="24" onClick={() => source?.readQueueAgain()}>
            Try again
          </Button>
        </p>
      ) : null}
    </div>
  )
}

const failureWords: Readonly<Record<NonNullable<FollowUp["failed"]>, string>> = {
  gone: "That chat is archived or deleted, or the question is gone.",
  unconfirmed: "It is not clear that arrived. Check the chat, or try again.",
  refused: "That did not send. Try again.",
}

function AnsweredRow({
  answer,
  focus,
  onSent,
}: {
  answer: HelperAnswer
  focus: RemovalFocus
  onSent: () => void
}) {
  const source = useInsightsSource()
  const followUp = useFollowUp(answer.sessionId, answer.askId)
  const [changing, setChanging] = useState(false)
  const [words, setWords] = useState("")
  const field = useRef<HTMLInputElement>(null)
  const spoken = useSpokenBox({
    name: "a change of plan",
    text: words,
    onText: setWords,
    field,
    isOpen: changing,
  })
  const delivered = () => {
    onSent()
    source?.readQueueAgain()
  }
  const onDelivered = useEffectEvent(delivered)
  useEffect(() => {
    if (followUp.delivered) onDelivered()
  }, [followUp.delivered])
  const send = () => {
    const text = words.trim()
    if (!text || followUp.busy || spoken.isLive) return
    void followUp.send(changeOfPlan(text, answer)).then((sent) => {
      if (!sent) return
      setChanging(false)
      if (sent === "delivered") delivered()
    })
  }
  return (
    <div
      className="decisions-view-row decisions-view-helper-row"
      data-decisions-helper-answered={answer.askId}
      {...focus}
    >
      <span className="decisions-view-row-text">
        <span className="decisions-view-row-q">{answer.question}</span>
        <span className="decisions-view-row-sub">
          <b>{answer.answer}</b> · {answer.why}
        </span>
        {changing || followUp.queued ? null : (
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
              ref={field}
              value={spoken.shown}
              readOnly={spoken.isLive}
              disabled={followUp.busy}
              data-decisions-change-input=""
              onChange={(event) => setWords(event.target.value)}
              onKeyDown={(event) => {
                if (spoken.onKeyDown(event)) return
                if (event.key === "Escape") {
                  event.preventDefault()
                  event.stopPropagation()
                  setChanging(false)
                }
              }}
            />
            <SpeakButton spoken={spoken} disabled={followUp.busy} />
            <Button
              type="submit"
              size="icon-sm"
              className="decisions-view-change-send"
              aria-label="Send the change"
              disabled={followUp.busy || spoken.isLive || !words.trim()}
            >
              <DesktopIcon name="send" />
            </Button>
          </form>
        ) : null}
        {followUp.queued || followUp.failed ? (
          <span className="decisions-view-row-sub" role="status">
            {followUp.failed
              ? failureWords[followUp.failed]
              : "Your change goes to the agent after this turn."}
          </span>
        ) : null}
      </span>
    </div>
  )
}

function ReturnedRow({
  returned,
  focus,
  onShown,
}: {
  returned: HelperReturn
  focus: RemovalFocus
  onShown: (reopened: string) => void
}) {
  const control = useShowAnyway(returned.sessionId, returned.askId, onShown)
  return (
    <div
      className="decisions-view-row decisions-view-helper-row"
      data-decisions-helper-returned={returned.askId}
      {...focus}
    >
      <span className="decisions-view-row-text">
        <span className="decisions-view-row-q">{returned.question}</span>
        <span className="decisions-view-row-sub">{returned.why}</span>
        <ShowAnywayButton
          control={control}
          question={returned.question}
          className="decisions-view-row-action"
          data-decisions-helper-show={returned.askId}
        />
        <ShowAnywayStatus control={control} className="decisions-view-row-sub" />
      </span>
    </div>
  )
}
