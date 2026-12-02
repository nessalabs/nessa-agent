import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
} from "react"
import { AutoPickLine } from "../chrome/auto-pick"
import { Button } from "@nessa-ui/react/button"
import { CheckboxList } from "@nessa-ui/react/checkbox-list"
import { Dialog } from "@nessa-ui/react/dialog"
import {
  Questionnaire,
  QuestionnaireChoice,
  QuestionnaireChoices,
  QuestionnaireInput,
  QuestionnaireItem,
} from "@nessa-ui/react/questionnaire"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { ReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { undoLabels } from "../../../../conversation"
import { DesktopIcon } from "../../../ui/icons"
import { useWorkspaceSelector, useWorkspaceStore } from "../../adapters/store/hooks"
import { selectWaitingDecisions } from "../../adapters/store/selectors"
import {
  entryOf,
  canSend,
  inFront,
  locked,
  pageReady,
  blankDraft,
  pickWords,
  whole,
  type SendOutcomeWord,
  type ViewerAnswered,
  type ViewerDraft,
  type ViewerState,
  type ViewerTarget,
} from "../../model/decisions-viewer"
import { failureWords, useDecisionAnswers } from "./decision-answers"
import {
  acceptedByDefault,
  answerText,
  suggested,
  type WaitingDecision,
} from "../../model/waiting-decisions"
import type { OwnerAskChoice } from "../../model/workspace-index"
import "./decisions-view.css"

const openEvent = "nessa:open-decisions"

export type DecisionTarget = ViewerTarget

export type IssueLink = (
  sessionId: string,
  askId: string,
) => { readonly label: string; readonly open: () => void } | null

export function openDecisions(target: DecisionTarget = {}) {
  window.dispatchEvent(new CustomEvent<DecisionTarget>(openEvent, { detail: target }))
}

export function useDecisionsOpening(): {
  open: boolean
  on: DecisionTarget | undefined
  close: () => void
} {
  const [opened, setOpened] = useState<{ on: DecisionTarget | undefined } | null>(null)
  useEffect(() => {
    const show = (event: Event) => {
      const asked: unknown = event instanceof CustomEvent ? event.detail : undefined
      setOpened({ on: targetOf(asked) })
    }
    window.addEventListener(openEvent, show)
    return () => window.removeEventListener(openEvent, show)
  }, [])
  const close = useCallback(() => setOpened(null), [])
  return { open: opened !== null, on: opened?.on, close }
}

function targetOf(asked: unknown): DecisionTarget | undefined {
  if (typeof asked !== "object" || asked === null) return undefined
  const { sessionId, askId } = asked as Record<string, unknown>
  return {
    sessionId: typeof sessionId === "string" ? sessionId : undefined,
    askId: typeof askId === "string" ? askId : undefined,
  }
}

export function DecisionsHost({
  open,
  on,
  onClose,
  title = "Needs you",
  issueLink,
}: {
  open: boolean
  on: DecisionTarget | undefined
  onClose: () => void
  title?: string
  issueLink?: IssueLink
}) {
  return open ? (
    <DecisionsSurface on={on} onClose={onClose} title={title} issueLink={issueLink} />
  ) : null
}

function typing(event: KeyboardEvent) {
  const target = event.target
  return (
    target instanceof HTMLElement &&
    (target.isContentEditable ||
      target instanceof HTMLTextAreaElement ||
      (target instanceof HTMLInputElement &&
        target.type !== "radio" &&
        target.type !== "checkbox"))
  )
}

/** The list beside the page, shown or hidden for as long as the window runs. */
let listShown = true

function DecisionsSurface({
  on,
  onClose,
  title,
  issueLink,
}: {
  on: DecisionTarget | undefined
  onClose: () => void
  title: string
  issueLink: IssueLink | undefined
}) {
  const { viewer, change, send, answer } = useDecisionAnswers()
  const store = useWorkspaceStore()
  const listed = useWorkspaceSelector(selectWaitingDecisions)
  useLayoutEffect(() => {
    change({ type: "open", on, listed: selectWaitingDecisions(store.getState()) })
  }, [change, on, store])
  const [side, setSide] = useState(listShown)
  const toggleSide = () => {
    listShown = !side
    setSide(listShown)
  }
  const [accepting, setAccepting] = useState(false)
  const pageKeys = useRef<((event: KeyboardEvent) => void) | null>(null)
  const { shown, index } = inFront(viewer, listed)
  const decision = index >= 0 ? shown[index] : undefined
  const waitingCount = shown.filter((each) => !locked(viewer, each)).length

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.defaultPrevented) return
    if ((event.metaKey || event.ctrlKey) && event.key === "\\") {
      event.preventDefault()
      toggleSide()
      return
    }
    if (accepting) return
    pageKeys.current?.(event)
    if (event.defaultPrevented) return
    if (typing(event) || event.metaKey || event.ctrlKey || event.altKey) return
    const key = event.key.toLowerCase()
    if (key === "j" || key === "k") {
      event.preventDefault()
      change({ type: "step", by: key === "j" ? 1 : -1, listed })
    }
  }

  const linkLabel = useWorkspaceSelector(() =>
    decision
      ? (issueLink?.(decision.sessionId, decision.ask.askId)?.label ?? null)
      : null,
  )
  const openLink = () => {
    const link = decision ? issueLink?.(decision.sessionId, decision.ask.askId) : null
    if (!link) return
    onClose()
    link.open()
  }
  const suggestible = shown.filter((each) => each.page === undefined).length

  return (
    <Dialog
      open
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
      size="full"
      title={title}
      showCloseButton={false}
      className="decisions-view"
      overlayClassName="decisions-view-overlay"
      data-decisions-view=""
      onKeyDown={onKeyDown}
    >
      <div className="decisions-view-frame" data-side={side ? "open" : "closed"}>
        <aside className="decisions-view-side" aria-label="Waiting on you" inert={!side}>
          <div className="decisions-view-side-in">
            <div className="decisions-view-side-top">
              <Button
                variant="plain"
                size="icon-sm"
                aria-label="Hide the list (⌘\)"
                data-decisions-side="hide"
                onClick={toggleSide}
              >
                <DesktopIcon name="sidebar" />
              </Button>
            </div>
            <div className="decisions-view-head">
              <DesktopIcon name="needsYou" />
              <span>{title}</span>
              <span className="decisions-view-head-count">{waitingCount || ""}</span>
            </div>
            <Queue
              shown={shown}
              answered={viewer.answered}
              viewer={viewer}
              front={decision?.ask.askId}
              onGo={(askId) => {
                setAccepting(false)
                change({ type: "go", askId, listed })
              }}
            />
            <p className="decisions-view-side-foot">
              {waitingCount ? `${waitingCount} waiting on you` : "Nothing waiting"}
            </p>
          </div>
        </aside>
        <section className="decisions-view-sheet">
          <header className="decisions-view-bar">
            {side ? null : (
              <Button
                variant="plain"
                size="icon-sm"
                aria-label="Show the list (⌘\)"
                data-decisions-side="show"
                onClick={toggleSide}
              >
                <DesktopIcon name="sidebar" />
              </Button>
            )}
            <Button
              variant="plain"
              size="icon-sm"
              aria-label="Back to the chat"
              onClick={onClose}
            >
              <DesktopIcon name="chevronLeft" />
            </Button>
            <p className="decisions-view-crumb" data-decisions-count="">
              <span className="decisions-view-crumb-up">{title}</span>
              <span className="decisions-view-crumb-sep" aria-hidden="true">
                /
              </span>
              <span className="decisions-view-crumb-here">
                {accepting
                  ? "Accept all"
                  : decision
                    ? `${decision.agent} · ${decision.title}`
                    : shown.length
                      ? ""
                      : viewer.answered.length
                        ? "All done"
                        : "Nothing waiting"}
              </span>
            </p>
            <div className="decisions-view-step">
              {suggestible > 1 || accepting ? (
                <Button
                  variant="plain"
                  size="28"
                  className="decisions-view-text-button"
                  aria-pressed={accepting}
                  data-decisions-accept-all=""
                  onClick={() => setAccepting(!accepting)}
                >
                  Accept all
                </Button>
              ) : null}
              {linkLabel && !accepting ? (
                <Button
                  variant="plain"
                  size="28"
                  className="decisions-view-text-button"
                  data-decisions-issue=""
                  onClick={openLink}
                >
                  {linkLabel}
                </Button>
              ) : null}
              {shown.length && !accepting ? (
                <span className="decisions-view-of" data-decisions-of="">
                  {index + 1} / {shown.length}
                </span>
              ) : null}
              <Button
                variant="plain"
                size="icon-sm"
                aria-label="Previous (K)"
                disabled={index <= 0 || accepting}
                data-decisions-step="previous"
                onClick={() => change({ type: "step", by: -1, listed })}
              >
                <DesktopIcon name="chevronUp" />
              </Button>
              <Button
                variant="plain"
                size="icon-sm"
                aria-label="Next (J)"
                disabled={index < 0 || index >= shown.length - 1 || accepting}
                data-decisions-step="next"
                onClick={() => change({ type: "step", by: 1, listed })}
              >
                <DesktopIcon name="chevronDown" />
              </Button>
              <Button variant="plain" size="icon-sm" aria-label="Close" onClick={onClose}>
                <DesktopIcon name="close" />
              </Button>
            </div>
          </header>
          <div className="decisions-view-scroll">
            {accepting ? (
              <AcceptAll
                decisions={shown.filter((each) => each.page === undefined)}
                answerable={(each) => canSend(viewer, listed, each.sessionId, each.item)}
                sending={viewer.flights}
                failures={viewer.failures}
                onSend={(chosen) => {
                  void Promise.all(
                    chosen.map((each) => {
                      const choice = suggested(each.ask)
                      return choice ? send(each, choice.label) : Promise.resolve(false)
                    }),
                  ).then((sent) => {
                    if (sent.every(Boolean)) setAccepting(false)
                  })
                }}
              />
            ) : decision ? (
              <DecisionPage
                key={decision.ask.askId}
                decision={decision}
                listed={listed}
                onLater={() => {
                  const open = shown.filter(
                    (each, at) => at !== index && !locked(viewer, each),
                  )
                  const next = open.find((each) => shown.indexOf(each) > index) ?? open[0]
                  if (next) change({ type: "go", askId: next.ask.askId, listed })
                  else onClose()
                }}
                send={send}
                answer={answer}
                keys={pageKeys}
              />
            ) : (
              <AllDone answered={viewer.answered} onClose={onClose} />
            )}
          </div>
        </section>
      </div>
    </Dialog>
  )
}

function agentGroups<T extends { readonly agent: string; readonly sessionId: string }>(
  items: readonly T[],
): readonly {
  readonly agent: string
  readonly sessionId: string
  readonly items: T[]
}[] {
  const groups: { agent: string; sessionId: string; items: T[] }[] = []
  for (const item of items) {
    const group = groups.find((each) => each.sessionId === item.sessionId)
    if (group) group.items.push(item)
    else groups.push({ agent: item.agent, sessionId: item.sessionId, items: [item] })
  }
  return groups
}

function Queue({
  shown,
  answered,
  viewer,
  front,
  onGo,
}: {
  shown: readonly WaitingDecision[]
  answered: readonly ViewerAnswered[]
  viewer: ViewerState
  front: string | undefined
  onGo: (askId: string) => void
}) {
  const done = answered.filter((each) => !shown.some((one) => one.item === each.item))
  const groups = agentGroups<
    { readonly agent: string; readonly sessionId: string; readonly title?: string } & (
      { readonly waiting: WaitingDecision } | { readonly answered: ViewerAnswered }
    )
  >([
    ...shown.map((each) => ({
      agent: each.agent,
      sessionId: each.sessionId,
      title: each.title,
      waiting: each,
    })),
    ...done.map((each) => ({
      agent: each.agent,
      sessionId: each.sessionId,
      answered: each,
    })),
  ])
  return (
    <div className="decisions-view-groups">
      {groups.map((group) => (
        <div key={group.sessionId} className="decisions-view-group">
          <div className="decisions-view-glabel">
            <RandomAvatar
              className="decisions-view-avatar"
              seed={group.sessionId}
              name={group.agent}
            />
            <span>{group.agent}</span>
            <span className="decisions-view-where">
              {group.items.find((one) => one.title)?.title}
            </span>
          </div>
          {group.items.map((one) => {
            if ("answered" in one)
              return one.answered.rows.map((row, at) => (
                <p
                  key={`${one.answered.item}-${at}`}
                  className="decisions-view-row"
                  data-done=""
                  data-decisions-answered=""
                >
                  <span className="decisions-view-row-q">{row.question}</span>
                  <span className="decisions-view-row-a">{row.answer}</span>
                </p>
              ))
            const each = one.waiting
            const kept = locked(viewer, each)
            const lock = entryOf(viewer.locks, each.ask.askId)
            return (
              <button
                key={each.ask.askId}
                type="button"
                className="decisions-view-row"
                aria-current={each.ask.askId === front || undefined}
                data-done={kept || undefined}
                data-decisions-row={each.ask.askId}
                onClick={() => onGo(each.ask.askId)}
              >
                <span className="decisions-view-row-q">{each.ask.question}</span>
                {kept && lock ? (
                  <span className="decisions-view-row-a">
                    {pickWords(each, lock.draft)}
                  </span>
                ) : null}
              </button>
            )
          })}
        </div>
      ))}
    </div>
  )
}

function DecisionPage({
  decision,
  listed,
  onLater,
  send,
  answer,
  keys,
}: {
  decision: WaitingDecision
  listed: readonly WaitingDecision[]
  onLater: () => void
  send: (decision: WaitingDecision, text: string) => Promise<boolean>
  answer: (decision: WaitingDecision, skip?: boolean) => Promise<boolean>
  keys: { current: ((event: KeyboardEvent) => void) | null }
}) {
  const { viewer, change } = useDecisionAnswers()
  const { ask, page } = decision
  const askId = ask.askId
  const draft = entryOf(viewer.drafts, askId)
  const lock = entryOf(viewer.locks, askId)
  const sending = entryOf(viewer.flights, decision.sessionId) !== undefined
  const answering = entryOf(viewer.flights, decision.sessionId) === decision.item
  const failure = entryOf(viewer.failures, decision.item)
  const ownField = useRef<HTMLInputElement>(null)
  const choicesRef = useRef<HTMLDivElement>(null)
  const ownAllowed = page ? page.field.freeText && !page.field.required : true
  const [ownOpen, setOwnOpen] = useState(draft !== undefined && "own" in draft)

  const text = !page && draft ? answerTextOf(decision, draft) : undefined
  const ready = page
    ? pageReady(page, draft) && !answering
    : text !== undefined && canSend(viewer, listed, decision.sessionId, decision.item)
  const decide = () => {
    if (!ready) return
    if (!page) {
      if (text) void send(decision, text)
      return
    }
    const { after } = change({ type: "lock", askId, listed })
    if (whole(after, listed, decision.item)) void answer(decision)
  }
  const setDraft = (next: ViewerDraft) => change({ type: "draft", askId, draft: next })

  useEffect(() => {
    if (ownOpen) {
      ownField.current?.focus()
      return
    }
    if (!viewer.moved) return
    const radios = choicesRef.current?.querySelectorAll<HTMLInputElement>("input")
    const target = [...(radios ?? [])].find((input) => input.checked) ?? radios?.[0]
    target?.focus({ preventScroll: true })
  }, [ownOpen, viewer.moved])

  const multiple = page?.field.multiSelect === true
  const picked =
    draft === undefined || "own" in draft || "none" in draft
      ? []
      : "picks" in draft
        ? draft.picks.map(String)
        : [String(draft.choice)]
  const pick = (value: readonly string[]) => {
    if (sending && answering) return
    setOwnOpen(false)
    if (multiple) setDraft({ picks: value.map(Number) })
    else if (value[0] !== undefined) setDraft({ choice: Number(value[0]) })
  }
  const onKeyDown = (event: KeyboardEvent) => {
    if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
      event.preventDefault()
      decide()
      return
    }
    if (typing(event) || event.metaKey || event.ctrlKey || event.altKey || lock) return
    const number = Number(event.key)
    if (number >= 1 && number <= ask.choices.length && !multiple) {
      event.preventDefault()
      pick([String(number - 1)])
    }
  }
  keys.current = onKeyDown
  const recommended = suggested(ask)

  return (
    <Questionnaire
      className="decisions-view-page"
      aria-busy={answering || undefined}
      data-decisions-decide={askId}
    >
      <QuestionnaireItem name={`decide-${askId}`}>
        <article className="decisions-view-brief" data-decisions-brief={askId}>
          {page && page.of > 1 ? (
            <p className="decisions-view-part">
              {page.at + 1} of {page.of}
              {page.field.header ? ` · ${page.field.header}` : ""}
            </p>
          ) : null}
          <h3 className="decisions-view-question" data-decisions-question="">
            {ask.question}
          </h3>
          {ask.summary ? <p className="decisions-view-ask">{ask.summary}</p> : null}
          {recommended ? (
            <p className="decisions-view-would" data-decisions-reason="">
              {decision.agent} suggests <b>{recommended.label}</b>
              {ask.reason ? `: ${ask.reason}` : "."}
            </p>
          ) : null}
          {ask.background ? <Description markdown={ask.background} /> : null}
          {ask.steps?.length ? (
            <details className="decisions-view-block">
              <summary>
                <DesktopIcon name="chevronRight" />
                What {decision.agent} did
                <span className="decisions-view-block-count">{ask.steps.length}</span>
              </summary>
              <ol className="decisions-view-steps">
                {ask.steps.map((step, at) => (
                  <li key={at}>{step}</li>
                ))}
              </ol>
            </details>
          ) : null}
          <div className="decisions-view-answer">
            <h4 className="decisions-view-label">Your answer</h4>
            {lock ? (
              <div className="decisions-view-card" data-done="">
                <div className="decisions-view-decided" data-decisions-decided="">
                  <span>You decided</span>
                  <b>{pickWords(decision, lock.draft)}</b>
                  {answering ? <span>Sending</span> : null}
                  <Button
                    variant="plain"
                    size="28"
                    className="decisions-view-text-button"
                    disabled={answering}
                    data-decisions-change=""
                    onClick={() => change({ type: "unlock", askId, listed })}
                  >
                    Change
                  </Button>
                </div>
              </div>
            ) : (
              <div className="decisions-view-card">
                <QuestionnaireChoices
                  ref={choicesRef}
                  variant="plain"
                  className="decisions-view-choices"
                  aria-label="Choices"
                  multiple={multiple}
                  value={picked}
                  onValueChange={pick}
                >
                  {ask.choices.map((choice, at) => (
                    <QuestionnaireChoice
                      key={`${at}-${choice.label}`}
                      value={String(at)}
                      disabled={answering}
                      className="decisions-view-choice"
                      data-decisions-choice={choice.label}
                    >
                      <span className="decisions-view-choice-label">{choice.label}</span>
                      {at === ask.recommended ? (
                        <span
                          className="decisions-view-suggested"
                          data-decisions-suggested=""
                        >
                          Suggested
                        </span>
                      ) : null}
                      {choice.consequence ? (
                        <span className="decisions-view-then">{choice.consequence}</span>
                      ) : null}
                      <Facts choice={choice} />
                    </QuestionnaireChoice>
                  ))}
                </QuestionnaireChoices>
                {ownOpen ? (
                  <QuestionnaireInput
                    ref={ownField}
                    className="decisions-view-own-field"
                    aria-label="Your answer"
                    placeholder={`Tell ${decision.agent} what to do instead`}
                    value={draft && "own" in draft ? draft.own : ""}
                    disabled={answering}
                    data-decisions-own=""
                    onChange={(event) => setDraft({ own: event.target.value })}
                    onKeyDown={(event) => {
                      if (
                        event.key === "Enter" &&
                        !event.metaKey &&
                        !event.ctrlKey &&
                        !event.nativeEvent.isComposing
                      ) {
                        event.preventDefault()
                        decide()
                      }
                    }}
                  />
                ) : null}
                <div className="decisions-view-card-foot">
                  {ownAllowed ? (
                    <Button
                      variant="plain"
                      size="28"
                      className="decisions-view-hint"
                      aria-pressed={ownOpen}
                      disabled={answering}
                      data-decisions-choice-own=""
                      onClick={() => {
                        if (ownOpen) ownField.current?.focus()
                        else {
                          setOwnOpen(true)
                          setDraft({ own: "" })
                        }
                      }}
                    >
                      Something else? Write it below.
                    </Button>
                  ) : (
                    <span className="decisions-view-spacer" />
                  )}
                  <Button
                    variant="plain"
                    size="28"
                    className="decisions-view-text-button"
                    data-decisions-later=""
                    onClick={onLater}
                  >
                    Later
                  </Button>
                  <Button
                    size="28"
                    className="decisions-view-decide"
                    disabled={!ready}
                    data-decisions-send=""
                    onClick={decide}
                  >
                    {answering && !page
                      ? "Sending"
                      : page && blankDraft(page, draft)
                        ? "Leave it"
                        : "Decide"}
                  </Button>
                </div>
              </div>
            )}
            {page && page.of > 1 && whole(viewer, listed, decision.item) && !answering ? (
              <div className="decisions-view-ask" data-decisions-whole="">
                Every part is decided.{" "}
                <Button
                  variant="plain"
                  size="28"
                  className="decisions-view-text-button"
                  data-decisions-answer=""
                  disabled={!canSend(viewer, listed, decision.sessionId, decision.item)}
                  onClick={() => void answer(decision)}
                >
                  Send the answer
                </Button>
              </div>
            ) : null}
            {page ? null : (
              <div className="decisions-view-auto-pick">
                <AutoPickLine sessionId={decision.sessionId} askId={askId} />
              </div>
            )}
            {failure && failure !== "sent" ? (
              <p
                role="status"
                className="decisions-view-failure"
                data-decisions-failure=""
              >
                {failureWords[failure]}
              </p>
            ) : null}
          </div>
        </article>
      </QuestionnaireItem>
    </Questionnaire>
  )
}

function answerTextOf(decision: WaitingDecision, draft: ViewerDraft): string | undefined {
  if ("picks" in draft || "none" in draft) return undefined
  return answerText(decision.ask, draft)
}

const effortWords = {
  small: "Small effort",
  medium: "Medium effort",
  large: "Large effort",
}

function Facts({ choice }: { choice: OwnerAskChoice }) {
  const facts = [
    ...(choice.pros ?? []).map((line) => `+ ${line}`),
    ...(choice.cons ?? []).map((line) => `− ${line}`),
    ...(choice.effort ? [effortWords[choice.effort]] : []),
    ...(choice.undo && choice.undo !== "easy" ? [undoLabels[choice.undo]] : []),
  ]
  if (facts.length === 0) return null
  return (
    <span className="decisions-view-facts" data-decisions-facts="">
      {facts.map((fact) => (
        <span key={fact}>{fact}</span>
      ))}
    </span>
  )
}

function Description({ markdown }: { markdown: string }) {
  const body = useRef<HTMLDivElement>(null)
  const [long, setLong] = useState(false)
  const [full, setFull] = useState(false)
  useLayoutEffect(() => {
    const element = body.current
    if (element) setLong(element.scrollHeight > 240 + 4)
  }, [markdown])
  return (
    <details className="decisions-view-block" open data-decisions-description="">
      <summary>
        <DesktopIcon name="chevronRight" />
        Description
      </summary>
      <div
        ref={body}
        className="decisions-view-desc"
        data-clamped={long && !full ? "" : undefined}
      >
        <ReplyMarkdown>{markdown}</ReplyMarkdown>
      </div>
      {long ? (
        <Button
          variant="plain"
          size="28"
          className="decisions-view-text-button"
          onClick={() => setFull(!full)}
        >
          {full ? "Show less" : "Show full description"}
        </Button>
      ) : null}
    </details>
  )
}

function AllDone({
  answered,
  onClose,
}: {
  answered: readonly ViewerAnswered[]
  onClose: () => void
}) {
  const rows = answered.reduce((count, each) => count + each.rows.length, 0)
  const groups = agentGroups(answered)
  const agents = new Set(answered.map((each) => each.agent)).size
  return (
    <section className="decisions-view-page decisions-view-done" data-decisions-empty="">
      <h3 className="decisions-view-question">
        {rows ? "You're all caught up" : "Nothing waits on you"}
      </h3>
      <p className="decisions-view-ask">
        {rows
          ? `You answered ${rows} question${rows === 1 ? "" : "s"} from ${agents} agent${agents === 1 ? "" : "s"}. They have picked up where they left off.`
          : "When an agent needs you to decide something, it shows up here."}
      </p>
      {groups.length ? (
        <div className="decisions-view-done-list">
          {groups.map((group) => (
            <section key={group.sessionId}>
              <div className="decisions-view-glabel">
                <RandomAvatar
                  className="decisions-view-avatar"
                  seed={group.sessionId}
                  name={group.agent}
                />
                <span>{group.agent}</span>
              </div>
              {group.items.flatMap((each) =>
                each.rows.map((row, at) => (
                  <p key={`${each.item}-${at}`} className="decisions-view-done-row">
                    <span>{row.question}</span>
                    <b>{row.answer}</b>
                  </p>
                )),
              )}
            </section>
          ))}
        </div>
      ) : null}
      <Button className="decisions-view-decide" onClick={onClose}>
        Back to the chat
      </Button>
    </section>
  )
}

function AcceptAll({
  decisions,
  answerable,
  sending,
  failures,
  onSend,
}: {
  decisions: readonly WaitingDecision[]
  answerable: (each: WaitingDecision) => boolean
  sending: Readonly<Record<string, string>>
  failures: Readonly<Record<string, SendOutcomeWord>>
  onSend: (chosen: readonly WaitingDecision[]) => void
}) {
  const [ticked, setTicked] = useState<readonly string[]>(() =>
    decisions
      .filter((each) => acceptedByDefault(each) && answerable(each))
      .map((each) => each.ask.askId),
  )
  const busy = decisions.some((each) => sending[each.sessionId] !== undefined)
  const chosen = decisions.filter(
    (each) => ticked.includes(each.ask.askId) && answerable(each),
  )
  return (
    <section
      className="decisions-view-page decisions-view-accept"
      data-decisions-accept=""
      aria-labelledby="accept-all"
    >
      <h3 id="accept-all" className="decisions-view-question">
        Accept the suggested answers
      </h3>
      <p className="decisions-view-ask">
        Ones that are easy to undo are ticked. Tick the rest only if you are sure.
      </p>
      <CheckboxList
        aria-labelledby="accept-all"
        value={ticked}
        disabled={busy}
        onValueChange={setTicked}
        options={decisions.map((each) => {
          const choice = suggested(each.ask)
          const failed = failures[each.item]
          return {
            value: each.ask.askId,
            label: each.ask.question,
            description: (
              <span
                className="decisions-view-accept-line"
                data-decisions-accept-row={each.sessionId}
              >
                <span>{choice ? `Suggests ${choice.label}` : "No suggestion"}</span>
                {choice?.undo && choice.undo !== "easy" ? (
                  <span className="decisions-view-undo" data-undo={choice.undo}>
                    {undoLabels[choice.undo]}
                  </span>
                ) : null}
                <span>{each.title}</span>
                {failed && failed !== "sent" ? (
                  <span className="decisions-view-failure" data-decisions-failure="">
                    {failureWords[failed]}
                  </span>
                ) : null}
              </span>
            ),
            disabled: !choice || (!busy && !answerable(each)),
          }
        })}
      />
      <div className="decisions-view-accept-actions">
        <Button
          className="decisions-view-decide"
          disabled={chosen.length === 0 || busy}
          data-decisions-accept-send=""
          onClick={() => onSend(chosen)}
        >
          {chosen.length === 1 ? "Send 1 answer" : `Send ${chosen.length} answers`}
        </Button>
      </div>
    </section>
  )
}
