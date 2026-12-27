import { useCallback, useEffect, useRef, useState } from "react"
import { Badge } from "@nessa-ui/react/badge"
import { Button } from "@nessa-ui/react/button"
import { FocusView } from "@nessa-ui/react/focus-view"
import { Input } from "@nessa-ui/react/input"
import { Kbd } from "@nessa-ui/react/kbd"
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
import { answerText, toPick } from "../../model/waiting-decisions"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectSession, selectWaitingDecisions } from "../../adapters/store/selectors"
import { undoLabels } from "../../../../conversation"
import { openSettings, useAutoPickWords } from "../../../settings"
import { DesktopIcon } from "../../../ui/icons"
import { canSend, entryOf } from "../../model/decisions-viewer"
import {
  failureWords,
  useDecisionAnswers,
  useWaitingAnswer,
} from "../decisions/decision-answers"
import { waitingForTurn } from "../failure-copy"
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
import "./chat-decisions.css"
import { composing } from "../../../ui/composing"

const filters: readonly { value: DecisionsFilter; label: string }[] = [
  { value: "waiting", label: "To decide" },
  { value: "all", label: "All" },
  { value: "decided", label: "Decided" },
]

const effortWords = {
  small: "Small effort",
  medium: "Medium effort",
  large: "Large effort",
}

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
  const waitingDecisions = useWorkspaceSelector(selectWaitingDecisions)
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
  const picked = draft && "choice" in draft ? draft.choice : null
  const [pendingNote, setPendingNote] = useState("")
  useEffect(() => setPendingNote(""), [selected])
  const note = draft && "choice" in draft ? (draft.note ?? "") : pendingNote
  const blocked = !live || !canSend(viewer, waitingDecisions, sessionId, live.item)
  const waiting = useWaitingAnswer(live)
  const failure = live && entryOf(viewer.failures, live.item)
  const {
    ask: askFolder,
    choosing,
    surface: folderWindow,
  } = useFolderAnswer((askId) => live?.ask.askId === askId)
  const write = useCallback(
    (index: number, words: string) => {
      if (live && !blocked && index < live.ask.choices.length)
        change({ type: "draft", askId: live.item, draft: { choice: index, note: words } })
    },
    [blocked, change, live],
  )
  const pick = useCallback(
    (index: number) => {
      if (!live || blocked) return
      const folder = live.ask.choices[index]?.picks
      if (folder && askFolder)
        return askFolder({
          askId: live.ask.askId,
          sessionId: live.sessionId,
          question: live.ask.question,
          onChosen: (words) => write(index, words),
        })
      const folderBefore = picked !== null && live.ask.choices[picked]?.picks
      write(index, index !== picked && (folder || folderBefore) ? "" : note)
    },
    [askFolder, blocked, live, note, picked, write],
  )
  // 1–4 picks a choice wherever focus is in the dialog, unless typing.
  const choices = live?.ask.choices.length ?? 0
  useEffect(() => {
    if (!choices || blocked || choosing) return
    const onKey = (event: KeyboardEvent) => {
      const target = event.target
      if (target instanceof HTMLInputElement || target instanceof HTMLTextAreaElement)
        return
      if (event.metaKey || event.ctrlKey || event.altKey) return
      if (!/^[1-4]$/.test(event.key)) return
      const index = Number(event.key) - 1
      if (index < choices) pick(index)
    }
    window.addEventListener("keydown", onKey)
    return () => window.removeEventListener("keydown", onKey)
  }, [choices, blocked, choosing, pick])
  const needsFolder =
    live !== undefined && picked !== null && live.ask.choices[picked]?.picks !== undefined
  const unpicked =
    live && picked !== null ? toPick(live.ask, { choice: picked, note }) : undefined
  const answer = () => {
    if (!live || blocked || picked === null) return
    if (unpicked !== undefined) return pick(unpicked)
    const text = answerText(live.ask, { choice: picked, note })
    if (text) void send(live, text, { choice: picked })
  }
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
  const footer = live ? (
    <div className="decisions-answer" data-decisions-answer="">
      <AutoPickLine sessionId={sessionId} askId={live.ask.askId} />
      <Input
        className="decisions-answer-note"
        aria-label={needsFolder ? "Folder" : "Note for the agent"}
        placeholder={needsFolder ? "The folder's path" : "Add a note (optional)"}
        value={note}
        disabled={blocked}
        data-decisions-note=""
        onChange={(event) =>
          picked === null
            ? setPendingNote(event.target.value)
            : write(picked, event.target.value)
        }
        onKeyDown={(event) => {
          if (event.key === "Enter" && !composing(event)) {
            event.preventDefault()
            answer()
          }
        }}
      />
      <Button
        disabled={picked === null || blocked || (unpicked !== undefined && !askFolder)}
        data-decisions-send=""
        onClick={answer}
      >
        {waiting
          ? "Queued"
          : picked === null
            ? "Pick a choice"
            : `Answer: ${live.ask.choices[picked]?.label ?? ""}`}
      </Button>
      {waiting ? (
        <p role="status" className="decisions-answer-failure" data-decisions-waiting="">
          {waitingForTurn}
        </p>
      ) : failure && failure !== "sent" ? (
        <p
          role="status"
          className="auto-pick-failed decisions-answer-failure"
          data-decisions-failure=""
        >
          {failureWords[failure]}
        </p>
      ) : null}
    </div>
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
            blocked={blocked}
            picked={live ? picked : null}
            onPick={pick}
          />
        ) : (
          <p className="chat-context-none decisions-dialog-empty">
            Pick a decision to see it
          </p>
        )}
        {footer}
      </FocusView>
      {folderWindow}
    </>
  )
}

/**
 * One decision in full, the expanded card: where it stands, the question
 * and its summary, how it was answered, each choice side by side with what
 * it does, its pros and cons, its effort and how hard it is to undo, and why
 * the agent recommends one. While it is the chat's waiting ask its choices
 * are picked here; once settled, the chosen one is marked and the rest dimmed.
 */
function DecisionDetail({
  sessionId,
  decision,
  asker,
  now,
  answering,
  blocked,
  picked,
  onPick,
}: {
  sessionId: string
  decision: Decision
  asker: string | undefined
  now: number
  answering: boolean
  blocked: boolean
  picked: number | null
  onPick: (index: number) => void
}) {
  const outcome = decision.outcome
  const state = stateOf(decision)
  const ask = decision.ask
  const chosen = outcome.state === "decided" ? outcome.choice : undefined
  const recommended = ask.choices[ask.recommended]
  return (
    <article className="decisions-detail" data-decision-detail={ask.askId}>
      <p className="decisions-detail-meta">
        <span className="decisions-dot" data-state={state} />
        <span data-state={state} className="decisions-dialog-state">
          {stateLabel(decision)}
        </span>
        <span>
          · Asked{asker ? ` by ${asker}` : ""} · {dayAndTime(decision.askedAtMs, now)}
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
          {/* What was said, unless it was only the choice's label or the pick's own words. */}
          {outcome.settledBy !== "auto_pick" &&
          outcome.text &&
          outcome.text !== answerLabel(decision) ? (
            <blockquote className="decisions-dialog-said">{outcome.text}</blockquote>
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
          const on = answering ? picked === index : chosen === index
          const body = (
            <>
              <span className="decisions-choice-radio" aria-hidden="true" />
              <span className="decisions-choice-head">
                <span className="decisions-dialog-choice">{choice.label}</span>
                {index === ask.recommended ? (
                  <Badge variant="secondary" className="decisions-choice-badge">
                    Recommended
                  </Badge>
                ) : null}
                {!answering && on ? (
                  <Badge variant="secondary" className="decisions-choice-badge">
                    {outcome.state === "decided" && outcome.settledBy === "auto_pick"
                      ? "Auto-picked"
                      : "Chosen"}
                  </Badge>
                ) : null}
                {answering ? (
                  <Kbd className="decisions-choice-key">{index + 1}</Kbd>
                ) : null}
              </span>
              <span className="decisions-choice-consequence">{choice.consequence}</span>
              {choice.pros?.length || choice.cons?.length ? (
                <span className="decisions-choice-trade">
                  {choice.pros?.map((pro) => (
                    <span key={`+${pro}`} data-pro="">
                      {pro}
                    </span>
                  ))}
                  {choice.cons?.map((con) => (
                    <span key={`-${con}`} data-con="">
                      {con}
                    </span>
                  ))}
                </span>
              ) : null}
              {choice.effort || choice.undo ? (
                <span className="decisions-choice-meta">
                  {choice.effort ? <span>{effortWords[choice.effort]}</span> : null}
                  {choice.undo ? (
                    <span data-undo={choice.undo}>{undoLabels[choice.undo]}</span>
                  ) : null}
                </span>
              ) : null}
            </>
          )
          return (
            <li
              key={choice.label}
              data-chosen={(!answering && on) || undefined}
              data-recommended={index === ask.recommended || undefined}
              data-dim={(outcome.state === "decided" && !on) || undefined}
            >
              {answering ? (
                <button
                  type="button"
                  className="decisions-choice"
                  aria-pressed={on}
                  disabled={blocked}
                  data-decisions-pick={index}
                  onClick={() => onPick(index)}
                >
                  {body}
                </button>
              ) : (
                <div className="decisions-choice">{body}</div>
              )}
            </li>
          )
        })}
      </ul>
      {recommended && ask.reason ? (
        <section className="decisions-detail-block">
          <h4>Why {recommended.label}</h4>
          <p className="decisions-dialog-why">{ask.reason}</p>
        </section>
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
