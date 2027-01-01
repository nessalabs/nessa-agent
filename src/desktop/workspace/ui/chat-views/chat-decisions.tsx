import { useCallback, useEffect, useRef, useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { FocusView } from "@nessa-ui/react/focus-view"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { useNow } from "../../../../clock"
import { clockTime, dayAndTime } from "../../../model/day-label"
import {
  answerLabel,
  answeredHead,
  decisionsByDay,
  decisionsFiltered,
  decisionsInOrder,
  filterFor,
  listLine,
  stateLabel,
  sentBackByHelper,
  stateOf,
  type Decision,
  type DecisionOutcome,
  type DecisionsFilter,
} from "../../model/decisions"
import { agentName, agentOf } from "../../model/workspace-index"
import { answerText, suggested, toPick } from "../../model/waiting-decisions"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectAnswerableDecisions } from "../../adapters/store/selectors"
import { openSettings, useAutoPickWords } from "../../../settings"
import { DesktopIcon } from "../../../ui/icons"
import {
  canSend,
  entryOf,
  notedChoice,
  ownDraft,
  picksOf,
  typedInto,
  withoutField,
  type ViewerDraft,
} from "../../model/decisions-viewer"
import { AnswerStatus } from "../decisions/answer-status"
import { useDecisionAnswers, useWaitingAnswer } from "../decisions/decision-answers"
import { DecisionOption } from "../decisions/decision-doc"
import { DecisionPill, draftMode } from "../decisions/decision-pill"
import { useInsightsSource } from "../decisions/decision-ports"
import { useFolderAnswer } from "../decisions/folder-answer"
import { useRemovalFocus } from "../decisions/removal-focus"
import {
  ShowAnywayButton,
  ShowAnywayStatus,
  useShowAnyway,
} from "../decisions/show-anyway"
import { AutoPickLine, ChangeAnswer } from "../chrome/auto-pick"
import { useDecisions } from "../chrome/decisions-source"
import type { ViewFrame } from "./view-frame"
import "../decisions/decisions-accent.css"
import "../decisions/decisions-view.css"
import { withoutTheTellingLine } from "../../../secrets"
import "../decisions/decisions-v2.css"
import "./chat-decisions.css"

const filters: readonly { value: DecisionsFilter; label: string }[] = [
  { value: "waiting", label: "To decide" },
  { value: "all", label: "All" },
  { value: "decided", label: "Decided" },
]

export function ChatDecisions({
  sessionId,
  askId,
  frame,
}: {
  sessionId: string
  askId: string | null
  frame: ViewFrame
}) {
  const now = useNow(60_000)
  const read = useDecisions(sessionId)
  const decisions = decisionsInOrder(read.state === "none" ? [] : (read.decisions ?? []))
  const openOn = askId ?? decisions[0]?.ask.askId ?? null
  return (
    <DecisionsFocus
      key={askId ?? ""}
      sessionId={sessionId}
      decisions={decisions}
      openOn={openOn}
      now={now}
      frame={frame}
      failed={read.state === "failed" ? read.retry : undefined}
    />
  )
}

function DecisionsFocus({
  sessionId,
  decisions,
  openOn,
  now,
  frame,
  failed,
}: {
  sessionId: string
  decisions: readonly Decision[]
  openOn: string | null
  now: number
  frame: ViewFrame
  failed: (() => void) | undefined
}) {
  const title = useWorkspaceSelector((state) => selectSession(state, sessionId)?.title)
  const model = useWorkspaceSelector((state) => selectSession(state, sessionId)?.model)
  const waitingDecisions = useWorkspaceSelector(selectAnswerableDecisions)
  const { viewer, change, send } = useDecisionAnswers()
  const projectId = useWorkspaceSelector(
    (state) => selectSession(state, sessionId)?.channelId,
  )
  const autoPickWords = useAutoPickWords(projectId)
  const [selected, setSelected] = useState(openOn)
  if (selected === null && openOn !== null) setSelected(openOn)
  const [filter, setFilter] = useState<DecisionsFilter>(() =>
    filterFor(decisions.find((decision) => decision.ask.askId === openOn)),
  )
  const listed = decisionsFiltered(decisions, filter)
  const decision = decisions.find((each) => each.ask.askId === selected)
  const live =
    decision?.outcome.state === "waiting"
      ? waitingDecisions.find(
          (each) => each.sessionId === sessionId && !each.page && each.item === selected,
        )
      : undefined
  const draft = live && entryOf(viewer.drafts, live.item)
  const picked = picksOf(draft)
  const recommended = live && suggested(live.ask)
  const chosen: ViewerDraft | undefined =
    draft && !("none" in draft)
      ? draft
      : live && recommended
        ? { choice: live.ask.recommended }
        : undefined
  const blocked = !live || !canSend(viewer, waitingDecisions, sessionId, live.item)
  const waiting = useWaitingAnswer(live)
  const sending =
    live !== undefined && entryOf(viewer.flights, live.sessionId) === live.item
  const {
    ask: askFolder,
    choosing,
    surface: folderWindow,
  } = useFolderAnswer((askId) => live?.ask.askId === askId)
  const write = useCallback(
    (next: ViewerDraft) => {
      if (live && !blocked) change({ type: "draft", askId: live.item, draft: next })
    },
    [blocked, change, live],
  )
  const pick = useCallback(
    (index: number) => {
      if (!live || blocked) return
      if (live.ask.choices[index]?.picks && askFolder)
        return askFolder({
          askId: live.ask.askId,
          focuses: true,
          sessionId: live.sessionId,
          question: live.ask.question,
          onChosen: (note) => write({ choice: index, note, noting: true }),
        })
      write(notedChoice(draft, index))
    },
    [askFolder, blocked, draft, live, write],
  )
  const openOwn = useCallback(
    (open: boolean) => {
      if (!live || blocked) return
      const next = open ? ownDraft(draft) : withoutField(draft)
      if (next) write(next)
      else change({ type: "undraft", askId: live.item })
    },
    [blocked, change, draft, live, write],
  )
  const choices = live?.ask.choices.length ?? 0
  useEffect(() => {
    if (!choices || blocked || choosing) return
    const onKey = (event: KeyboardEvent) => {
      const target = event.target
      if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement)
        return
      if (event.metaKey || event.ctrlKey || event.altKey) return
      const key = event.key.toLowerCase()
      const index = /^[a-d]$/.test(key)
        ? key.charCodeAt(0) - 97
        : /^[1-4]$/.test(key)
          ? Number(key) - 1
          : choices
      if (key !== "t" && index >= choices) return
      event.preventDefault()
      if (key === "t") openOwn(true)
      else pick(index)
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [choices, blocked, choosing, openOwn, pick])
  const unpicked =
    live && chosen && "choice" in chosen ? toPick(live.ask, chosen) : undefined
  const text =
    live && chosen && !("picks" in chosen) && !("none" in chosen)
      ? answerText(live.ask, chosen)
      : undefined
  const goes = !blocked && (unpicked === undefined ? !!text : askFolder !== undefined)
  const answer = () => {
    if (!live || !goes) return
    if (unpicked !== undefined) return pick(unpicked)
    if (!text) return
    const kept = withoutField(draft)
    if (kept) write(kept)
    void send(
      live,
      text,
      chosen && "choice" in chosen ? { choice: chosen.choice } : undefined,
    )
  }
  const later = () => {
    const at = listed.findIndex((each) => each.ask.askId === selected)
    const next = [...listed.slice(at + 1), ...listed.slice(0, Math.max(at, 0))].find(
      (each) => each.outcome.state === "waiting",
    )
    if (next) setSelected(next.ask.askId)
    else frame.onClose()
  }
  const goLabel =
    live && chosen && "choice" in chosen
      ? live.ask.choices[chosen.choice]?.label
      : undefined
  const sidebar = (
    <>
      <SegmentedControl
        aria-label="Show"
        variant="glass"
        className="decisions-filter"
        value={filter}
        onValueChange={(value) => {
          const chosen = filters.find((each) => each.value === value)
          if (chosen) setFilter(chosen.value)
        }}
      >
        {filters.map(({ value, label }) => (
          <SegmentedControlOption key={value} value={value} data-filter={value}>
            {label}
          </SegmentedControlOption>
        ))}
      </SegmentedControl>
      <div className="decisions-dialog-items">
        {listed.length === 0 ? (
          <p className="chat-context-none decisions-dialog-none">
            {filter === "waiting" ? "Nothing waits on you" : "Nothing decided yet"}
          </p>
        ) : (
          decisionsByDay(listed, now).map(({ day, decisions: onDay }) => (
            <section key={day} className="decisions-dialog-day" aria-label={day}>
              <h3 className="decisions-day">{day}</h3>
              <ul className="decisions-dialog-list" aria-label="Decisions">
                {onDay.map((each) => (
                  <li key={each.ask.askId} data-decision={each.ask.askId}>
                    <button
                      type="button"
                      className="decisions-dialog-item"
                      aria-current={each.ask.askId === selected || undefined}
                      data-state={stateOf(each)}
                      onClick={() => setSelected(each.ask.askId)}
                    >
                      <span className="decisions-dot" data-state={stateOf(each)} />
                      <span className="decisions-dialog-question">
                        {each.ask.question}
                      </span>
                      <span className="decisions-dialog-line">{listLine(each, now)}</span>
                    </button>
                  </li>
                ))}
              </ul>
            </section>
          ))
        )}
      </div>
      <div className="decisions-dialog-foot">
        <button
          type="button"
          className="decisions-dialog-settings"
          data-decisions-settings=""
          onClick={() => {
            frame.onClose()
            openSettings("decisions")
          }}
        >
          <DesktopIcon name="timer" size={14} aria-hidden="true" />
          <span className="decisions-dialog-settings-words">
            {autoPickWords ?? "Auto-pick"}
          </span>
          <span className="decisions-dialog-settings-go">
            Settings
            <DesktopIcon name="chevronRight" size={12} aria-hidden="true" />
          </span>
        </button>
      </div>
      {failed ? (
        <p className="chat-context-none" data-decisions-failed="">
          Could not refresh ·{" "}
          <Button variant="link" size="sm" onClick={failed}>
            Try again
          </Button>
        </p>
      ) : null}
    </>
  )
  const pill = live ? (
    <DecisionPill
      decision={live}
      mode={draftMode(live.ask, draft)}
      isSending={blocked}
      go={
        waiting ? (
          "Queued"
        ) : sending ? (
          "Sending"
        ) : goLabel ? (
          <>
            Go with <b>{goLabel}</b>
          </>
        ) : (
          "Decide"
        )
      }
      goDisabled={!goes}
      picked={picked}
      multiple={false}
      ownAllowed
      rethinkAllowed={false}
      noteAllowed
      onGo={answer}
      onPick={pick}
      onOwn={openOwn}
      onOwnText={(words) => write(typedInto(draft, words))}
      onRethink={() => {}}
      onUndo={() => {}}
      onChange={() => {}}
      onLater={later}
      status={<AnswerStatus decision={live} />}
    />
  ) : null
  return (
    <>
      <FocusView
        container={frame.container}
        open
        onOpenChange={(next) => {
          if (!next) frame.onClose()
        }}
        title="Decisions"
        description={title}
        data-decisions-dialog=""
        sidebar={{
          content: sidebar,
          label: "Decisions",
          available: true,
          hidden: frame.sidebarHidden,
          onHiddenChange: frame.onSidebarHiddenChange,
        }}
        sideChat={frame.sideChat}
      >
        {decision ? (
          <DecisionDetail
            sessionId={sessionId}
            decision={decision}
            asker={model ? agentName(agentOf(model)) : undefined}
            now={now}
            answering={live !== undefined}
            picked={picked}
            note={
              draft && "choice" in draft && !draft.noting && !sending
                ? draft.note
                : undefined
            }
            pill={pill}
          />
        ) : (
          <p className="chat-context-none decisions-dialog-empty">
            Pick a decision to see it
          </p>
        )}
      </FocusView>
      {folderWindow}
    </>
  )
}

function DecisionDetail({
  sessionId,
  decision,
  asker,
  now,
  answering,
  picked,
  note,
  pill,
}: {
  sessionId: string
  decision: Decision
  asker: string | undefined
  now: number
  answering: boolean
  picked: readonly number[]
  note: string | undefined
  pill: ReactNode
}) {
  const outcome = decision.outcome
  const state = stateOf(decision)
  const ask = decision.ask
  const chosen = outcome.state === "decided" ? outcome.choice : undefined
  return (
    <article
      className="decisions-detail decisions-surface"
      data-decision-detail={ask.askId}
    >
      <p className="decisions-detail-meta">
        <span data-state={state} className="decisions-dialog-state">
          {stateLabel(decision)}
        </span>{" "}
        · Asked{asker ? ` by ${asker}` : ""} ·{" "}
        <span className="decisions-detail-time">
          {dayAndTime(decision.askedAtMs, now)}
        </span>
      </p>
      <header className="decisions-detail-head">
        <h3 className="decisions-detail-question">{ask.question}</h3>
        {ask.summary ? <p className="decisions-detail-summary">{ask.summary}</p> : null}
      </header>
      {outcome.state === "decided" ? (
        <div
          className="decisions-detail-banner"
          data-auto={outcome.settledBy === "auto_pick" || undefined}
          data-decided=""
        >
          <p className="decisions-detail-banner-head">
            <b>{answeredHead(decision)}</b>
            <span className="decisions-dialog-line">{dayAndTime(outcome.atMs, now)}</span>
          </p>
          {outcome.settledBy === "auto_pick" ? (
            <p className="decisions-dialog-line" data-auto-picked="">
              No answer in time, so the recommended choice was sent.
            </p>
          ) : null}
          {outcome.settledBy !== "auto_pick" &&
          outcome.text &&
          outcome.text !== answerLabel(decision) ? (
            <blockquote className="decisions-dialog-said">
              {withoutTheTellingLine(outcome.text).text}
            </blockquote>
          ) : null}
          <ChangeAnswer sessionId={sessionId} decision={decision} />
        </div>
      ) : null}
      {outcome.state === "returned" ? (
        <ReturnedBanner
          key={ask.askId}
          sessionId={sessionId}
          decision={decision}
          outcome={outcome}
          now={now}
        />
      ) : null}
      {outcome.state === "replaced" ? (
        <div className="decisions-detail-banner" data-replaced="">
          <p className="decisions-detail-banner-head">
            <b>Not answered</b>
            <span className="decisions-dialog-line">{clockTime(outcome.atMs)}</span>
          </p>
          <p className="decisions-dialog-line">A newer question took its place.</p>
        </div>
      ) : null}
      {outcome.state === "withdrawn" ? (
        <div className="decisions-detail-banner" data-replaced="">
          <p className="decisions-detail-banner-head">
            <b>Not answered</b>
            <span className="decisions-dialog-line">{clockTime(outcome.atMs)}</span>
          </p>
          <p className="decisions-dialog-line">
            The person it was for can no longer use this chat.
          </p>
        </div>
      ) : null}
      {state === "screening" ? (
        <p className="decisions-dialog-line" data-screening="">
          The helper is reading it first. You can answer once it reaches you.
        </p>
      ) : null}
      {state === "waiting" && !answering ? (
        <p className="decisions-dialog-line">Answer it in the chat.</p>
      ) : null}
      <ul className="decisions-detail-choices" aria-label="Choices">
        {ask.choices.map((choice, index) => {
          const on = answering ? picked.includes(index) : chosen === index
          return (
            <li key={choice.label} data-chosen={(!answering && on) || undefined}>
              <DecisionOption
                askId={ask.askId}
                choice={choice}
                at={index}
                recommended={index === ask.recommended}
                reason={index === ask.recommended ? ask.reason : undefined}
                picked={on}
                note={on ? note : undefined}
                tag={
                  !answering && on ? (
                    <span className="decision-doc-tag">
                      {outcome.state === "decided" && outcome.settledBy === "auto_pick"
                        ? "Auto-picked"
                        : "Chosen"}
                    </span>
                  ) : undefined
                }
              />
            </li>
          )
        })}
      </ul>
      {pill ? (
        <div className="decisions-answer" data-decisions-answer="">
          <AutoPickLine sessionId={sessionId} askId={ask.askId} />
          {pill}
        </div>
      ) : null}
    </article>
  )
}

function ReturnedBanner({
  sessionId,
  decision,
  outcome,
  now,
}: {
  sessionId: string
  decision: Decision
  outcome: Extract<DecisionOutcome, { state: "returned" }>
  now: number
}) {
  const { askId, question } = decision.ask
  const insights = useInsightsSource()
  const control = useShowAnyway(sessionId, askId)
  const offered = decision.canShowAnyway === true && insights !== null
  const banner = useRef<HTMLDivElement>(null)
  const focus = useRemovalFocus(offered ? [askId] : [], () =>
    banner.current?.querySelector<HTMLElement>("[data-show-anyway-answer]"),
  )
  return (
    <div
      ref={banner}
      className="decisions-detail-banner"
      data-returned=""
      data-returned-by={outcome.settledBy}
      {...focus(askId)}
    >
      <p className="decisions-detail-banner-head">
        <b>{outcome.settledBy === "helper" ? sentBackByHelper : "You sent it back"}</b>
        <span className="decisions-dialog-line">{dayAndTime(outcome.atMs, now)}</span>
      </p>
      <blockquote className="decisions-dialog-said">{outcome.reason}</blockquote>
      {offered ? (
        <ShowAnywayButton
          control={control}
          question={question}
          className="decisions-returned-action"
          data-decision-show-anyway={askId}
        />
      ) : null}
      <ShowAnywayStatus control={control} className="decisions-dialog-line" />
    </div>
  )
}
