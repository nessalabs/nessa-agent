import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type KeyboardEvent,
  type ReactNode,
} from "react"
import { AutoPickLine } from "../chrome/auto-pick"
import { Button } from "@nessa-ui/react/button"
import { CheckboxList } from "@nessa-ui/react/checkbox-list"
import { Dialog } from "@nessa-ui/react/dialog"
import { EmptyState } from "@nessa-ui/react/empty-state"
import {
  Questionnaire,
  QuestionnaireChoice,
  QuestionnaireChoices,
  QuestionnaireInput,
  QuestionnaireItem,
} from "@nessa-ui/react/questionnaire"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@nessa-ui/react/table"
import { useNow } from "../../../../clock"
import { undoLabels } from "../../../../conversation"
import { DesktopIcon } from "../../../ui/icons"
import {
  resendMessage,
  sendMessage,
  type SendOutcome,
} from "../../adapters/store/commands"
import {
  useWorkspaceDispatch,
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../adapters/store/hooks"
import { selectOutbox, selectWaitingDecisions } from "../../adapters/store/selectors"
import { ago } from "../../model/decisions"
import {
  canSend,
  fitsInline,
  inFront,
  openViewer,
  viewerReducer,
  type SendOutcomeWord,
  type ViewerDraft,
  type ViewerEvent,
  type ViewerState,
  type ViewerTarget,
} from "../../model/decisions-viewer"
import {
  acceptedByDefault,
  answerText,
  optionFacts,
  suggested,
  type OptionFact,
  type WaitingDecision,
} from "../../model/waiting-decisions"
import type { OwnerAsk } from "../../model/workspace-index"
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
  title = "Decisions",
  issueLink,
}: {
  open: boolean
  on: DecisionTarget | undefined
  onClose: () => void
  title?: string
  issueLink?: IssueLink
}) {
  const store = useWorkspaceStore()
  const [viewer, change, read] = useViewer(() =>
    openViewer(selectWaitingDecisions(store.getState()), undefined),
  )
  return open ? (
    <DecisionsSurface
      on={on}
      onClose={onClose}
      title={title}
      issueLink={issueLink}
      viewer={viewer}
      change={change}
      read={read}
    />
  ) : null
}

const failureWords: Record<Exclude<SendOutcomeWord, "sent">, string> = {
  "not-asked": "Not sent: this chat no longer asks it.",
  failed: "Not sent. Send again, or answer in the chat.",
  unknown: "Not known if it was sent. Check the chat before answering again.",
}

const outcomeWords: Record<SendOutcome, SendOutcomeWord> = {
  sent: "sent",
  "not-asked": "failed",
  unknown: "unknown",
  refused: "failed",
}

type ViewerChange = (event: ViewerEvent) => {
  readonly before: ViewerState
  readonly after: ViewerState
}

function useViewer(
  open: () => ViewerState,
): readonly [ViewerState, ViewerChange, () => ViewerState] {
  const [viewer, setViewer] = useState(open)
  const held = useRef(viewer)
  const change = useCallback((event: ViewerEvent) => {
    const before = held.current
    const after = viewerReducer(before, event)
    held.current = after
    if (after !== before) setViewer(after)
    return { before, after }
  }, [])
  const read = useCallback(() => held.current, [])
  return [viewer, change, read] as const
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

function DecisionsSurface({
  on,
  onClose,
  title,
  issueLink,
  viewer,
  change,
  read,
}: {
  on: DecisionTarget | undefined
  onClose: () => void
  title: string
  issueLink: IssueLink | undefined
  viewer: ViewerState
  change: ViewerChange
  read: () => ViewerState
}) {
  const dispatch = useWorkspaceDispatch()
  const store = useWorkspaceStore()
  const now = useNow(60_000)
  const listed = useWorkspaceSelector(selectWaitingDecisions)
  useLayoutEffect(() => {
    change({ type: "open", on, listed: selectWaitingDecisions(store.getState()) })
  }, [change, on, store])
  const [accepting, setAccepting] = useState(false)
  const { shown, index } = inFront(viewer, listed)
  const decision = index >= 0 ? shown[index] : undefined
  const draft = decision ? viewer.drafts[decision.ask.askId] : undefined
  const sending = decision ? viewer.flights[decision.sessionId] !== undefined : false
  const answering = decision
    ? viewer.flights[decision.sessionId] === decision.ask.askId
    : false
  const failure = decision ? viewer.failures[decision.ask.askId] : undefined
  const ownField = useRef<HTMLInputElement>(null)
  const choicesRef = useRef<HTMLDivElement>(null)

  const send = useCallback(
    (each: WaitingDecision, text: string) => {
      const askId = each.ask.askId
      const sessionId = each.sessionId
      const current = selectWaitingDecisions(store.getState())
      const prior = read().messages[askId]
      const retry =
        prior !== undefined &&
        prior.text === text &&
        selectOutbox(store.getState(), sessionId).some(
          (message) => message.id === prior.id && message.delivery?.state === "failed",
        )
      const message = retry ? prior : { id: crypto.randomUUID(), text }
      const { before, after } = change({
        type: "send",
        sessionId,
        askId,
        message,
        listed: current,
      })
      const admitted =
        after.flights[sessionId] === askId && before.flights[sessionId] !== askId
      if (!admitted) {
        const asked = current.some(
          (one) => one.sessionId === sessionId && one.ask.askId === askId,
        )
        if (!asked) change({ type: "refused", askId, outcome: "not-asked" })
        return Promise.resolve(false)
      }
      const going = retry
        ? resendMessage({ sessionId, messageId: message.id, initiator: "person" })
        : sendMessage({ sessionId, text, messageId: message.id, initiator: "person" })
      return dispatch(going).then((outcome) => {
        const word = outcomeWords[outcome]
        change({
          type: "settled",
          sessionId,
          askId,
          outcome: word,
          listed: selectWaitingDecisions(store.getState()),
        })
        return word === "sent"
      })
    },
    [change, dispatch, read, store],
  )
  useEffect(() => {
    change({ type: "listed", listed })
  }, [change, listed])

  const text = decision && draft ? answerText(decision.ask, draft) : undefined
  const ready =
    decision !== undefined &&
    text !== undefined &&
    canSend(viewer, listed, decision.sessionId, decision.ask.askId)
  const decide = () => {
    if (decision && text && ready) void send(decision, text)
  }
  const setDraft = (next: ViewerDraft) => {
    if (decision) change({ type: "draft", askId: decision.ask.askId, draft: next })
  }
  const ownWords = draft !== undefined && "own" in draft
  const askId = decision?.ask.askId
  useEffect(() => {
    if (ownWords) {
      ownField.current?.focus()
      return
    }
    if (!viewer.moved || askId === undefined) return
    const radios = choicesRef.current?.querySelectorAll<HTMLInputElement>("input")
    const target = [...(radios ?? [])].find((input) => input.checked) ?? radios?.[0]
    target?.focus({ preventScroll: true })
  }, [ownWords, viewer.moved, askId])

  const onKeyDown = (event: KeyboardEvent) => {
    if (accepting || event.defaultPrevented) return
    if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
      event.preventDefault()
      decide()
      return
    }
    if (typing(event) || event.metaKey || event.ctrlKey || event.altKey) return
    const key = event.key.toLowerCase()
    if (key === "j" || key === "k") {
      event.preventDefault()
      change({ type: "step", by: key === "j" ? 1 : -1, listed })
      return
    }
    const picked = Number(event.key)
    if (
      decision &&
      !sending &&
      !ownWords &&
      picked >= 1 &&
      picked <= decision.ask.choices.length
    ) {
      event.preventDefault()
      setDraft({ choice: picked - 1 })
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
  const full = decision ? !fitsInline(decision.ask) : false
  const picked = draft === undefined || "own" in draft ? [] : [String(draft.choice)]

  const choices = decision ? (
    <QuestionnaireChoices
      ref={choicesRef}
      variant="plain"
      className="decisions-view-choices"
      data-placement={full ? "foot" : "body"}
      aria-label="Choices"
      value={picked}
      onValueChange={(value) => {
        const chosen = value[0]
        if (chosen !== undefined && !sending) setDraft({ choice: Number(chosen) })
      }}
    >
      {decision.ask.choices.map((choice, at) => (
        <QuestionnaireChoice
          key={choice.label}
          value={String(at)}
          disabled={sending}
          className="decisions-view-choice"
          data-decisions-choice={choice.label}
        >
          <span className="decisions-view-choice-label">{choice.label}</span>
          {at === decision.ask.recommended ? (
            <span className="decisions-view-suggested" data-decisions-suggested="">
              Suggested
            </span>
          ) : null}
          {full ? null : (
            <span className="decisions-view-then">{choice.consequence}</span>
          )}
        </QuestionnaireChoice>
      ))}
    </QuestionnaireChoices>
  ) : null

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
      <div
        className="decisions-view-frame"
        data-decisions-decide={accepting ? undefined : decision?.ask.askId}
      >
        <header className="decisions-view-bar">
          <span className="decisions-view-count" data-decisions-count="">
            {title}
            {shown.length ? (
              <span className="decisions-view-of">
                {index + 1} / {shown.length}
              </span>
            ) : null}
          </span>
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
          <span className="decisions-view-spacer" />
          {shown.length > 1 || accepting ? (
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
          <Button variant="plain" size="icon-sm" aria-label="Close" onClick={onClose}>
            <DesktopIcon name="close" />
          </Button>
        </header>
        <div className="decisions-view-body">
          {shown.length === 0 ? (
            <EmptyState
              className="decisions-view-empty"
              data-decisions-empty=""
              title={viewer.decided.length ? "All caught up" : "Nothing waits on you"}
              description={
                viewer.decided.length
                  ? "The agents carry on with your answers."
                  : "When an agent needs you to decide something, it shows up here."
              }
              action={
                <Button variant="secondary" onClick={onClose}>
                  Back to work
                </Button>
              }
            />
          ) : accepting ? (
            <AcceptAll
              decisions={shown}
              answerable={(each) =>
                canSend(viewer, listed, each.sessionId, each.ask.askId)
              }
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
            <Questionnaire
              className="decisions-view-inner"
              aria-busy={sending || undefined}
            >
              <QuestionnaireItem name={`decide-${decision.ask.askId}`}>
                <Brief decision={decision} now={now} full={full}>
                  {full ? null : choices}
                </Brief>
                {ownWords ? (
                  <QuestionnaireInput
                    ref={ownField}
                    className="decisions-view-own-field"
                    aria-label="Your answer"
                    placeholder={`Tell ${decision.agent} what to do`}
                    value={draft && "own" in draft ? draft.own : ""}
                    disabled={sending}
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
                <div className="decisions-view-auto-pick">
                  <AutoPickLine
                    sessionId={decision.sessionId}
                    askId={decision.ask.askId}
                  />
                </div>
                {failure && failure !== "sent" ? (
                  <p
                    role="status"
                    className="decisions-view-failure"
                    data-decisions-failure=""
                  >
                    {failureWords[failure]}
                  </p>
                ) : null}
              </QuestionnaireItem>
            </Questionnaire>
          ) : null}
        </div>
        {decision && !accepting ? (
          <footer className="decisions-view-foot">
            {full ? choices : <span className="decisions-view-spacer" />}
            <Button
              variant="plain"
              size="28"
              className="decisions-view-text-button"
              aria-pressed={ownWords}
              disabled={sending}
              data-decisions-choice-own=""
              onClick={() => {
                if (ownWords) ownField.current?.focus()
                else setDraft({ own: "" })
              }}
            >
              In my own words
            </Button>
            <Button disabled={!ready} data-decisions-send="" onClick={decide}>
              {answering ? "Sending" : "Send"}
            </Button>
          </footer>
        ) : null}
      </div>
    </Dialog>
  )
}

const factNames: Record<OptionFact, string> = {
  consequence: "What happens",
  pros: "For",
  cons: "Against",
  effort: "Effort",
  undo: "Undo",
}

const effortWords = { small: "Small", medium: "Medium", large: "Large" } as const

const undoWords = { easy: "Easy", costly: "Costly", no: "Can't" } as const

function Brief({
  decision,
  now,
  full,
  children,
}: {
  decision: WaitingDecision
  now: number
  full: boolean
  children: ReactNode
}) {
  const { ask } = decision
  const facts = useMemo(() => optionFacts(ask), [ask])
  return (
    <article className="decisions-view-brief" data-decisions-brief={ask.askId}>
      <div className="decisions-view-meta">
        <RandomAvatar
          className="decisions-view-avatar"
          seed={decision.sessionId}
          name={decision.agent}
        />
        <span>
          {decision.agent} asked {ago(decision.askedAtMs, now)}
        </span>
        <span aria-hidden="true">·</span>
        <span className="decisions-view-chat">{decision.title}</span>
      </div>
      <h3 className="decisions-view-question" data-decisions-question="">
        {ask.question}
      </h3>
      {full ? (
        <>
          {ask.summary ? (
            <section aria-labelledby={`situation-${ask.askId}`}>
              <h4 id={`situation-${ask.askId}`} className="decisions-view-label">
                Situation
              </h4>
              <p className="decisions-view-prose">{ask.summary}</p>
            </section>
          ) : null}
          <section aria-labelledby={`options-${ask.askId}`}>
            <h4 id={`options-${ask.askId}`} className="decisions-view-label">
              Options
            </h4>
            <Table
              edgeFade
              className="decisions-view-options"
              data-decisions-options=""
              style={{ "--decisions-choices": ask.choices.length } as CSSProperties}
            >
              <TableHeader>
                <TableRow>
                  <TableHead>
                    <span className="sr-only">Fact</span>
                  </TableHead>
                  {ask.choices.map((each, at) => (
                    <TableHead
                      key={each.label}
                      data-suggested={at === ask.recommended || undefined}
                    >
                      {each.label}
                      {at === ask.recommended ? (
                        <small className="decisions-view-head-note">Suggested</small>
                      ) : null}
                    </TableHead>
                  ))}
                </TableRow>
              </TableHeader>
              <TableBody>
                {facts.map((fact) => (
                  <TableRow key={fact} data-fact={fact}>
                    <TableHead scope="row" className="decisions-view-fact">
                      {factNames[fact]}
                    </TableHead>
                    {ask.choices.map((each) => (
                      <TableCell
                        key={each.label}
                        data-undo={fact === "undo" ? each.undo : undefined}
                      >
                        <FactCell choice={each} fact={fact} />
                      </TableCell>
                    ))}
                  </TableRow>
                ))}
              </TableBody>
            </Table>
          </section>
          {ask.reason ? (
            <section aria-labelledby={`would-${ask.askId}`}>
              <h4 id={`would-${ask.askId}`} className="decisions-view-label">
                What {decision.agent} would do
              </h4>
              <p className="decisions-view-prose" data-decisions-reason="">
                {ask.reason}
              </p>
            </section>
          ) : null}
        </>
      ) : (
        <>
          {ask.summary ? <p className="decisions-view-summary">{ask.summary}</p> : null}
          {children}
        </>
      )}
    </article>
  )
}

function FactCell({
  choice,
  fact,
}: {
  choice: OwnerAsk["choices"][number]
  fact: OptionFact
}) {
  switch (fact) {
    case "consequence":
      return <>{choice.consequence}</>
    case "pros":
    case "cons": {
      const lines = choice[fact] ?? []
      return lines.length ? (
        <ul className="decisions-view-lines" data-sign={fact === "pros" ? "+" : "-"}>
          {lines.map((line) => (
            <li key={line}>{line}</li>
          ))}
        </ul>
      ) : (
        <span className="decisions-view-none">—</span>
      )
    }
    case "effort":
      return choice.effort ? (
        <>{effortWords[choice.effort]}</>
      ) : (
        <span className="decisions-view-none">—</span>
      )
    case "undo":
      return choice.undo ? <>{undoWords[choice.undo]}</> : null
  }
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
      className="decisions-view-inner decisions-view-accept"
      data-decisions-accept=""
      aria-labelledby="accept-all"
    >
      <h3 id="accept-all" className="decisions-view-question">
        Accept the suggested answers
      </h3>
      <p className="decisions-view-summary">
        Ones that are easy to undo are ticked. Tick the rest only if you are sure.
      </p>
      <CheckboxList
        aria-labelledby="accept-all"
        value={ticked}
        disabled={busy}
        onValueChange={setTicked}
        options={decisions.map((each) => {
          const choice = suggested(each.ask)
          const failed = failures[each.ask.askId]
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
