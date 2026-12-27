import {
  Fragment,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from "react"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import { AutoPickLine } from "../chrome/auto-pick"
import { Button } from "@nessa-ui/react/button"
import { CheckboxList } from "@nessa-ui/react/checkbox-list"
import { Dialog } from "@nessa-ui/react/dialog"
import { undoLabels } from "../../../../conversation"
import { DesktopIcon } from "../../../ui/icons"
import { useWorkspaceSelector, useWorkspaceStore } from "../../adapters/store/hooks"
import { openSession } from "../../adapters/store/commands"
import { selectWaitingDecisions } from "../../adapters/store/selectors"
import {
  entryOf,
  canLock,
  canSend,
  inFront,
  locked,
  blankDraft,
  pickWords,
  whole,
  type ViewerAnswered,
  type ViewerDraft,
  type ViewerState,
} from "../../model/decisions-viewer"
import { waitingForTurn } from "../failure-copy"
import { failureWords, useDecisionAnswers, useWaitingAnswer } from "./decision-answers"
import {
  acceptable,
  acceptedByDefault,
  answerText,
  queueGroups,
  suggested,
  toPick,
  type WaitingDecision,
} from "../../model/waiting-decisions"
import { hasStaleRuleBasis } from "../../model/decision-insights"
import "./decisions-accent.css"
import "./decisions-view.css"
import "./decisions-v2.css"
import { DecisionDoc, optionId } from "./decision-doc"
import { useFolderAnswer, type FolderQuestion } from "./folder-answer"
import { DecisionPill, HeldPill, optionLetter, type PillMode } from "./decision-pill"
import {
  selectActiveGatewayId,
  selectChannel,
  selectSession,
} from "../../adapters/store/selectors"
import { parseQualifiedId } from "../../model/gateway-id"
import { callOn } from "../../model/decisions-call"
import {
  useCallState,
  useInsightsSource,
  useProjectRules,
  useScreensV2,
} from "./decision-ports"
import {
  TalkPill,
  TalkThroughButton,
  CallTranscript,
  useChosenOnCall,
  useTalk,
  useTalkBridge,
  type TalkPillView,
} from "./decisions-talk"
import {
  markReasonHandled,
  ReasonDock,
  reasonHandled,
  reasonStart,
  type PendingReason,
  type ReasonProgress,
} from "./decision-reason"
import { DecisionsOverview } from "./decisions-overview"
import { HelperRows, ScreeningLine } from "./decisions-helper"

import type { DecisionTarget, IssueLink } from "./decisions-opening"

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
let overviewProject: string | null = null

export function resetOverviewProject() {
  overviewProject = null
}

export default function DecisionsSurface({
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
  const { viewer, change, send, release, unhold } = useDecisionAnswers()
  const store = useWorkspaceStore()
  const close = useCallback(() => {
    release()
    onClose()
  }, [onClose, release])
  const modal = on?.from === "chat"
  const listed = useWorkspaceSelector(selectWaitingDecisions)
  useLayoutEffect(() => {
    change({ type: "open", on, listed: selectWaitingDecisions(store.getState()) })
  }, [change, on, store])
  const [side, setSide] = useState(listShown && !modal)
  const toggleSide = () => {
    if (modal) return
    listShown = !side
    setSide(listShown)
  }
  const [accepting, setAccepting] = useState(false)
  const insights = useInsightsSource()
  const activeGatewayId = useWorkspaceSelector(selectActiveGatewayId)
  const [place, setPlace] = useState<"queue" | "overview">("queue")
  const [project, setProject] = useState(() =>
    overviewProject !== null &&
    parseQualifiedId(overviewProject).gatewayId === activeGatewayId
      ? overviewProject
      : null,
  )
  const chooseProject = (next: string | null) => {
    overviewProject = next
    setProject(next)
  }
  useEffect(() => {
    if (project !== null && parseQualifiedId(project).gatewayId !== activeGatewayId) {
      overviewProject = null
      setProject(null)
    }
  }, [activeGatewayId, project])
  const overview = place === "overview" && insights !== null && !modal
  const talk = useTalk()
  const call = useCallState()
  const [transcript, setTranscript] = useState(false)
  const transcriptShown = transcript && callOn(call)
  const [handled, setHandled] = useState<readonly string[]>([])
  const [reasonHeld, setReasonHeld] = useState<{
    readonly pending: PendingReason
    readonly progress: ReasonProgress
  }>()
  const reason = reasonHeld?.pending
  const pageKeys = useRef<((event: KeyboardEvent) => void) | null>(null)
  const { shown, index } = inFront(viewer, listed)
  const decision = index >= 0 ? shown[index] : undefined
  const waitingCount = shown.filter((each) => !locked(viewer, each)).length
  const later = (askId: string) => {
    const at = shown.findIndex((each) => each.ask.askId === askId)
    const open = shown.filter((each, step) => step !== at && !locked(viewer, each))
    const next = open.find((each) => shown.indexOf(each) > at) ?? open[0]
    if (next) change({ type: "go", askId: next.ask.askId, listed })
    else close()
  }
  const goTo = (askId: string) => {
    const { after } = change({ type: "go", askId, listed })
    if (after.front !== askId) return false
    setAccepting(false)
    setPlace("queue")
    return true
  }
  useTalkBridge({ front: overview ? undefined : decision, onLater: later, onOpen: goTo })
  const against = insights
    ? viewer.answered.find(
        (each) =>
          each.against && !handled.includes(each.item) && !reasonHandled(each.item),
      )
    : undefined
  useEffect(() => {
    if (!against?.against || reason) return
    const state = store.getState()
    const projectId = selectSession(state, against.sessionId)?.channelId
    markReasonHandled(against.item)
    setHandled((was) => [...was, against.item])
    if (!projectId) return
    setReasonHeld({
      pending: {
        sessionId: against.sessionId,
        askId: against.item,
        letter: optionLetter(against.against.choice),
        projectId,
        projectName: selectChannel(state, projectId)?.name ?? projectId,
      },
      progress: reasonStart,
    })
  }, [against, reason, store])
  const reasonAsk = reason?.askId
  const doneReason = useCallback(
    () => setReasonHeld((was) => (was?.pending.askId === reasonAsk ? undefined : was)),
    [reasonAsk],
  )
  const moveReason = useCallback(
    (change: (was: ReasonProgress) => ReasonProgress) =>
      setReasonHeld((was) =>
        was && was.pending.askId === reasonAsk
          ? { ...was, progress: change(was.progress) }
          : was,
      ),
    [reasonAsk],
  )
  const reasonDock = reasonHeld ? (
    <ReasonDock
      key={reasonHeld.pending.askId}
      pending={reasonHeld.pending}
      progress={reasonHeld.progress}
      onProgress={moveReason}
      onDone={doneReason}
    />
  ) : undefined

  const onKeyDown = (event: KeyboardEvent) => {
    if (event.defaultPrevented) return
    if ((event.metaKey || event.ctrlKey) && event.key === "\\") {
      event.preventDefault()
      toggleSide()
      return
    }
    if (accepting) return
    if (!overview) pageKeys.current?.(event)
    if (event.defaultPrevented) return
    if (typing(event) || event.metaKey || event.ctrlKey || event.altKey) return
    const key = event.key.toLowerCase()
    if (key === "v" && talk && !modal) {
      event.preventDefault()
      talk.toggle()
      return
    }
    if (overview) return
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
    close()
    link.open()
  }
  const suggestible = shown.filter(acceptable).length
  const folder = useFolderAnswer((askId) =>
    listed.some((each) => each.ask.askId === askId),
  )

  return (
    <>
      <Dialog
        open
        onOpenChange={(next) => {
          if (!next) close()
        }}
        onEscapeKeyDown={(event) => {
          if (
            event.target instanceof Element &&
            event.target.closest(
              '[data-decision-pill] input, [data-decisions-project-filter="open"], .decisions-overview-edit',
            )
          )
            event.preventDefault()
        }}
        size="full"
        title={title}
        showCloseButton={false}
        className="decisions-view"
        overlayClassName={
          modal
            ? "decisions-view-overlay decisions-view-overlay-modal"
            : "decisions-view-overlay"
        }
        data-decisions-view=""
        data-place={modal ? "modal" : "page"}
        onKeyDown={onKeyDown}
      >
        <div className="decisions-view-frame" data-side={side ? "open" : "closed"}>
          <aside
            className="decisions-view-side"
            aria-label="Waiting on you"
            inert={!side}
          >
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
              {insights && !modal ? (
                <SegmentedControl
                  className="decisions-view-places"
                  aria-label="Decisions"
                  value={place}
                  onValueChange={(next) => {
                    if (next === "queue" || next === "overview") setPlace(next)
                  }}
                >
                  <SegmentedControlOption value="queue" data-decisions-place="queue">
                    Queue
                  </SegmentedControlOption>
                  <SegmentedControlOption
                    value="overview"
                    data-decisions-place="overview"
                  >
                    Overview
                  </SegmentedControlOption>
                </SegmentedControl>
              ) : null}
              <div className="decisions-view-head">
                <span>{title}</span>
                <span className="decisions-view-head-count">{waitingCount || ""}</span>
                {modal ? null : <TalkThroughButton />}
              </div>
              <ScreeningLine />
              <div className="decisions-view-lists">
                <Queue
                  shown={shown}
                  answered={viewer.answered}
                  viewer={viewer}
                  front={overview ? undefined : decision?.ask.askId}
                  onGo={goTo}
                />
                <HelperRows />
              </div>
            </div>
          </aside>
          <section
            className="decisions-view-sheet"
            data-transcript={transcriptShown ? "open" : undefined}
          >
            <header className="decisions-view-bar">
              {side || modal ? null : (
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
              {modal ? null : (
                <Button
                  variant="plain"
                  size="icon-sm"
                  aria-label="Back to the chat"
                  onClick={close}
                >
                  <DesktopIcon name="chevronLeft" />
                </Button>
              )}
              <p className="decisions-view-crumb" data-decisions-count="" hidden={modal}>
                <span className="decisions-view-crumb-up">{title}</span>
                <span className="decisions-view-crumb-sep" aria-hidden="true">
                  /
                </span>
                <span className="decisions-view-crumb-here">
                  {overview
                    ? "Overview"
                    : accepting
                      ? "Accept all"
                      : decision
                        ? decision.title
                        : shown.length
                          ? ""
                          : viewer.answered.length
                            ? "All done"
                            : "Nothing waiting"}
                </span>
              </p>
              <div className="decisions-view-step">
                {!modal && !overview && (suggestible > 1 || accepting) ? (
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
                {linkLabel && !accepting && !overview ? (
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
                {shown.length && !accepting && !modal && !overview ? (
                  <span className="decisions-view-of" data-decisions-of="">
                    {index + 1} / {shown.length}
                  </span>
                ) : null}
                {modal || overview ? null : (
                  <>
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
                  </>
                )}
                <Button variant="plain" size="icon-sm" aria-label="Close" onClick={close}>
                  <DesktopIcon name="close" />
                </Button>
              </div>
            </header>
            <div className="decisions-view-scroll">
              {insights && !modal ? (
                <SegmentedControl
                  className="decisions-view-places decisions-view-places-narrow"
                  aria-label="Decisions"
                  value={place}
                  onValueChange={(next) => {
                    if (next === "queue" || next === "overview") setPlace(next)
                  }}
                >
                  <SegmentedControlOption
                    value="queue"
                    data-decisions-place-narrow="queue"
                  >
                    Queue
                  </SegmentedControlOption>
                  <SegmentedControlOption
                    value="overview"
                    data-decisions-place-narrow="overview"
                  >
                    Overview
                  </SegmentedControlOption>
                </SegmentedControl>
              ) : null}
              {overview ? (
                <DecisionsOverview
                  projectId={project}
                  onProject={chooseProject}
                  onAnswer={goTo}
                />
              ) : accepting ? (
                <AcceptAll
                  decisions={shown.filter(acceptable)}
                  answerable={(each) =>
                    canSend(viewer, listed, each.sessionId, each.item)
                  }
                  sending={viewer.flights}
                  onSend={(chosen) => {
                    void Promise.all(
                      chosen.map((each) => {
                        const choice = suggested(each.ask)
                        return choice
                          ? send(each, choice.label, { choice: each.ask.recommended })
                          : Promise.resolve(false)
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
                  onLater={() => later(decision.ask.askId)}
                  keys={pageKeys}
                  onAskFolder={folder.ask}
                  reasonDock={reasonDock}
                  transcriptOpen={transcriptShown}
                  onTranscript={() => setTranscript(!transcriptShown)}
                  onOpenChat={() => {
                    close()
                    void store.dispatch(openSession({ sessionId: decision.sessionId }))
                  }}
                />
              ) : (
                <AllDone
                  answered={viewer.answered}
                  onClose={close}
                  reasonDock={reasonDock}
                />
              )}
              {viewer.held &&
              (overview || accepting || decision?.item !== viewer.held.item) ? (
                <HeldPill
                  words={viewer.held.text}
                  back={viewer.held.returning === true}
                  onUndo={() => {
                    if (viewer.held) unhold(viewer.held.item)
                  }}
                />
              ) : null}
            </div>
          </section>
          {transcriptShown ? (
            <CallTranscript onClose={() => setTranscript(false)} />
          ) : null}
        </div>
      </Dialog>
      {folder.surface}
    </>
  )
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
  const gone = answered.filter((each) => !shown.some((one) => one.item === each.item))
  const groups = [
    { label: "Decided", rows: gone.filter((each) => !each.sentBack) },
    { label: "Sent back", rows: gone.filter((each) => each.sentBack) },
  ].filter((group) => group.rows.length > 0)
  const { urgent, ruleQuestions, calm } = queueGroups(shown)
  const hasMultipleGroups =
    Number(urgent.length > 0) +
      Number(ruleQuestions.length > 0) +
      Number(calm.length > 0) >
    1
  const row = (each: WaitingDecision) => {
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
        <span className="decisions-view-row-text">
          <span className="decisions-view-row-q">{each.ask.question}</span>
          <span className="decisions-view-row-sub">{each.title}</span>
        </span>
        {kept && lock ? (
          <span className="decisions-view-row-a">{pickWords(each, lock.draft)}</span>
        ) : null}
      </button>
    )
  }
  return (
    <div className="decisions-view-list">
      {urgent.length > 0 && hasMultipleGroups ? (
        <p className="decisions-view-list-label">Waiting on you</p>
      ) : null}
      {urgent.map(row)}
      {ruleQuestions.length > 0 ? (
        <p className="decisions-view-list-label" data-decisions-rule-questions="">
          Rule questions
        </p>
      ) : null}
      {ruleQuestions.map(row)}
      {calm.length > 0 && hasMultipleGroups ? (
        <p className="decisions-view-list-label">Not urgent</p>
      ) : null}
      {calm.map(row)}
      {groups.map((group) => (
        <Fragment key={group.label}>
          <p className="decisions-view-list-label">{group.label}</p>
          {group.rows.flatMap((each) =>
            each.rows.map((row, at) => (
              <p
                key={`${each.item}-${at}`}
                className="decisions-view-row"
                data-done=""
                data-decisions-answered={each.sentBack ? "sent-back" : ""}
              >
                <span className="decisions-view-row-q">{row.question}</span>
                <span className="decisions-view-row-a">{row.answer}</span>
              </p>
            )),
          )}
        </Fragment>
      ))}
    </div>
  )
}

function reducedMotion(): boolean {
  return (
    document.documentElement.dataset.motion === "reduced" ||
    window.matchMedia("(prefers-reduced-motion: reduce)").matches
  )
}

function DecisionPage({
  decision,
  listed,
  onLater,
  keys,
  onAskFolder,
  onOpenChat,
  reasonDock,
  transcriptOpen,
  onTranscript,
}: {
  decision: WaitingDecision
  listed: readonly WaitingDecision[]
  onLater: () => void
  keys: { current: ((event: KeyboardEvent) => void) | null }
  onAskFolder: ((question: FolderQuestion) => void) | undefined
  onOpenChat: () => void
  reasonDock: ReactNode
  transcriptOpen: boolean
  onTranscript: () => void
}) {
  const { viewer, change, answer, hold, unhold } = useDecisionAnswers()
  const { ask, page } = decision
  const askId = ask.askId
  const draft = entryOf(viewer.drafts, askId)
  const lock = entryOf(viewer.locks, askId)
  const answering = entryOf(viewer.flights, decision.sessionId) === decision.item
  const held = viewer.held?.item === decision.item ? viewer.held : undefined
  const waiting = useWaitingAnswer(decision)
  const pageRef = useRef<HTMLElement>(null)
  const ownAllowed = page ? page.field.freeText && !page.field.required : true
  const ownOpen = draft !== undefined && "own" in draft
  const rethinking = ownOpen && draft.rethink === true
  const noting = draft !== undefined && "choice" in draft && draft.noting === true
  const multiple = page?.field.multiSelect === true
  const recommended = suggested(ask)
  const fromCall = useChosenOnCall(askId)
  const talking = callOn(useCallState())
  const screensV2 = useScreensV2()
  const insights = useInsightsSource()
  const hasRuleAssumption =
    ask.assumptions?.some((assumption) => assumption.basis === "rule") === true
  const ruleList = useProjectRules(
    insights && hasRuleAssumption ? decision.channelId : undefined,
  )
  const staleRule = hasStaleRuleBasis(ask, ruleList?.rules, ruleList?.truncated ?? false)
  const [folded, setFolded] = useState(false)

  const chosen: ViewerDraft | undefined =
    page || (draft !== undefined && !("none" in draft))
      ? draft
      : recommended
        ? { choice: ask.recommended }
        : undefined
  const text = !page && chosen ? answerTextOf(decision, chosen) : undefined
  const ready = page
    ? canLock(viewer, listed, askId) && !answering
    : text !== undefined && canSend(viewer, listed, decision.sessionId, decision.item)
  const unpicked =
    !page && !answering && chosen && "choice" in chosen ? toPick(ask, chosen) : undefined
  const goes = ready || (unpicked !== undefined && (onAskFolder !== undefined || !noting))
  const decide = () => {
    if (unpicked !== undefined) return pick(unpicked)
    if (!ready) return
    if (!page) {
      if (!text) return
      if (draft && "choice" in draft && draft.noting)
        setDraft({ choice: draft.choice, ...(draft.note ? { note: draft.note } : {}) })
      hold(
        decision,
        text,
        rethinking
          ? { returning: true }
          : chosen && "choice" in chosen
            ? { choice: chosen.choice }
            : {},
      )
      return
    }
    const { after } = change({ type: "lock", askId, listed })
    if (whole(after, listed, decision.item)) void answer(decision)
  }
  const setDraft = (next: ViewerDraft) => change({ type: "draft", askId, draft: next })

  const picked =
    draft === undefined || "own" in draft || "none" in draft
      ? []
      : "picks" in draft
        ? draft.picks
        : [draft.choice]
  const pick = (index: number) => {
    if (answering || held || lock) return
    if (multiple)
      setDraft({
        picks: picked.includes(index)
          ? picked.filter((at) => at !== index)
          : [...picked, index].sort((a, b) => a - b),
      })
    else if (page) setDraft({ choice: index })
    else if (ask.choices[index]?.picks && onAskFolder)
      onAskFolder({
        askId,
        focuses: true,
        sessionId: decision.sessionId,
        question: ask.question,
        onChosen: (note) => setDraft({ choice: index, note, noting: true }),
      })
    else
      setDraft({
        choice: index,
        noting: true,
        ...(draft && "choice" in draft && draft.choice === index && draft.note
          ? { note: draft.note }
          : {}),
      })
    pageRef.current?.ownerDocument
      .getElementById(optionId(askId, index))
      ?.scrollIntoView({
        block: "nearest",
        behavior: reducedMotion() ? "auto" : "smooth",
      })
  }
  const openOwn = (open: boolean) => {
    if (answering || held) return
    if (open) setDraft({ own: ownOpen && !rethinking ? draft.own : "" })
    else if (draft && "choice" in draft && draft.noting)
      setDraft({ choice: draft.choice, ...(draft.note ? { note: draft.note } : {}) })
    else change({ type: "undraft", askId })
  }
  const rethink = (wrong?: string) => {
    if (answering || held || lock || page) return
    setDraft({
      own: wrong === undefined ? "" : `“${wrong}” isn't true. `,
      rethink: true,
    })
  }
  const typeInto = (words: string) => {
    if (draft && "choice" in draft && draft.noting)
      setDraft({ choice: draft.choice, noting: true, ...(words ? { note: words } : {}) })
    else setDraft(rethinking ? { own: words, rethink: true } : { own: words })
  }

  useEffect(() => {
    if (!viewer.moved || ownOpen || noting) return
    pageRef.current
      ?.querySelector<HTMLButtonElement>(
        "[data-decisions-send], [data-decisions-rethink-primary]",
      )
      ?.focus({ preventScroll: true })
  }, [noting, ownOpen, viewer.moved])

  const onKeyDown = (event: KeyboardEvent) => {
    if (
      typing(event) &&
      !(event.target instanceof Node && pageRef.current?.contains(event.target))
    )
      return
    if ((event.metaKey || event.ctrlKey) && event.key === "Enter") {
      event.preventDefault()
      if (staleRule && picked.length === 0 && !page && !ownOpen && !noting) {
        rethink()
      } else {
        decide()
      }
      return
    }
    if (typing(event) || event.metaKey || event.ctrlKey || event.altKey || lock || held)
      return
    const key = event.key.toLowerCase()
    if (folded && (/^[a-dtrv]$/.test(key) || event.key === "Enter")) setFolded(false)
    const letter = key.length === 1 ? key.charCodeAt(0) - 97 : -1
    const number = Number(event.key) - 1
    const index =
      letter >= 0 && letter < ask.choices.length
        ? letter
        : number >= 0 && number < ask.choices.length
          ? number
          : -1
    if (index >= 0) {
      event.preventDefault()
      pick(index)
      return
    }
    if (key === "t" && ownAllowed) {
      event.preventDefault()
      openOwn(true)
      return
    }
    if (key === "r" && !page) {
      event.preventDefault()
      rethink()
      return
    }
    if (
      event.key === "Enter" &&
      !(event.target instanceof HTMLButtonElement) &&
      !(event.target instanceof HTMLAnchorElement)
    ) {
      event.preventDefault()
      if (staleRule && picked.length === 0 && !page && !ownOpen && !noting) {
        rethink()
      } else {
        decide()
      }
    }
  }
  keys.current = onKeyDown

  const mode: PillMode = held
    ? {
        kind: "held",
        words: held.text,
        ...(held.returning ? { back: true as const } : {}),
      }
    : lock
      ? { kind: "decided", words: pickWords(decision, lock.draft), busy: answering }
      : ownOpen
        ? rethinking
          ? { kind: "rethink", text: draft.own }
          : { kind: "own", text: draft.own }
        : noting
          ? {
              kind: "note",
              letter: optionLetter(draft.choice),
              label: ask.choices[draft.choice]?.label ?? "",
              text: draft.note ?? "",
              ...(ask.choices[draft.choice]?.picks ? { needs: "folder" as const } : {}),
            }
          : { kind: "choose" }
  const foldable = screensV2 && mode.kind === "choose" && !talking && !reasonDock
  useEffect(() => {
    if (!foldable) {
      setFolded(false)
      return
    }
    const scroller = pageRef.current?.closest(".decisions-view-scroll")
    if (!scroller) return
    let last = scroller.scrollTop
    const onScroll = () => {
      const y = scroller.scrollTop
      const dy = y - last
      if (dy >= 6 && y >= 40) setFolded(true)
      else if (dy <= -6) setFolded(false)
      if (Math.abs(dy) >= 6) last = y
    }
    scroller.addEventListener("scroll", onScroll, { passive: true })
    return () => scroller.removeEventListener("scroll", onScroll)
  }, [foldable])
  const talkView: TalkPillView | undefined = !talking
    ? undefined
    : held
      ? {
          kind: "held",
          words: held.text,
          ...(held.returning ? { back: true as const } : {}),
        }
      : mode.kind !== "choose" || (draft && "choice" in draft && !draft.fromCall)
        ? undefined
        : draft && "choice" in draft
          ? {
              kind: "filled",
              label: ask.choices[draft.choice]?.label ?? "",
              ...(draft.note ? { note: draft.note } : {}),
            }
          : { kind: "listening" }
  const goChoice =
    chosen && "choice" in chosen ? ask.choices[chosen.choice]?.label : undefined
  const go =
    answering && !page ? (
      waiting ? (
        "Queued"
      ) : (
        "Sending"
      )
    ) : page ? (
      blankDraft(page, draft) ? (
        "Leave it"
      ) : (
        "Decide"
      )
    ) : goChoice ? (
      <>
        Go with <b>{goChoice}</b>
      </>
    ) : (
      "Decide"
    )

  return (
    <section
      ref={pageRef}
      className="decisions-view-page decision-doc-page"
      aria-busy={answering || undefined}
      data-decisions-decide={askId}
    >
      <DecisionDoc
        decision={decision}
        picked={picked}
        note={
          draft && "choice" in draft && !draft.noting && !held && !answering
            ? draft.note
            : undefined
        }
        fromCall={fromCall}
        onNotTrue={page ? undefined : rethink}
        onOpenChat={onOpenChat}
      />
      {page && page.of > 1 && whole(viewer, listed, decision.item) && !answering ? (
        <div className="decision-doc-lede" data-decisions-whole="">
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
      {page || staleRule || ask.kind === "rule" ? null : (
        <div className="decisions-view-auto-pick">
          <AutoPickLine sessionId={decision.sessionId} askId={askId} />
        </div>
      )}
      {(held ? undefined : reasonDock) ??
        (talkView ? (
          <div className="decision-pill-dock">
            <AnswerStatus decision={decision} />
            <TalkPill
              view={talkView}
              transcriptOpen={transcriptOpen}
              sendDisabled={!goes}
              onSend={decide}
              onUndo={() => unhold(decision.item)}
              onTranscript={onTranscript}
            />
          </div>
        ) : (
          <DecisionPill
            decision={decision}
            folded={folded}
            onUnfold={() => setFolded(false)}
            mode={mode}
            go={go}
            goDisabled={!goes}
            picked={picked}
            multiple={multiple}
            ownAllowed={ownAllowed}
            rethinkAllowed={!page}
            staleRule={staleRule}
            onGo={decide}
            onPick={pick}
            onOwn={openOwn}
            onOwnText={typeInto}
            onRethink={() => rethink()}
            onUndo={() => unhold(decision.item)}
            onChange={() => change({ type: "unlock", askId, listed })}
            onLater={onLater}
            status={<AnswerStatus decision={decision} />}
          />
        ))}
    </section>
  )
}

function answerTextOf(decision: WaitingDecision, draft: ViewerDraft): string | undefined {
  if ("picks" in draft || "none" in draft) return undefined
  return answerText(decision.ask, draft)
}

function AllDone({
  answered,
  onClose,
  reasonDock,
}: {
  answered: readonly ViewerAnswered[]
  onClose: () => void
  reasonDock: ReactNode
}) {
  const count = (back: boolean) =>
    answered
      .filter((each) => (each.sentBack === true) === back)
      .reduce((sum, each) => sum + each.rows.length, 0)
  const decided = count(false)
  const sentBack = count(true)
  const rows = decided + sentBack
  const agents = new Set(answered.map((each) => each.agent)).size
  const from = `from ${agents} agent${agents === 1 ? "" : "s"}`
  const did = [
    ...(decided
      ? [`answered ${decided} question${decided === 1 ? "" : "s"} ${from}`]
      : []),
    ...(sentBack
      ? [
          decided
            ? `sent ${sentBack} back`
            : `sent ${sentBack} question${sentBack === 1 ? "" : "s"} back ${from}`,
        ]
      : []),
  ].join(" and ")
  return (
    <section className="decisions-view-page decisions-view-done" data-decisions-empty="">
      <h3 className="decisions-view-question">
        {rows ? "You're all caught up" : "Nothing waits on you"}
      </h3>
      <p className="decisions-view-ask">
        {rows
          ? `You ${did}. They have picked up where they left off.`
          : "When an agent needs you to decide something, it shows up here."}
      </p>
      {rows ? (
        <div className="decisions-view-done-list">
          {answered.flatMap((each) =>
            each.rows.map((row, at) => (
              <p key={`${each.item}-${at}`} className="decisions-view-done-row">
                <span>{row.question}</span>
                <b>{each.sentBack ? `Sent back: ${row.answer}` : row.answer}</b>
              </p>
            )),
          )}
        </div>
      ) : null}
      <Button className="decisions-view-decide" onClick={onClose}>
        Back to the chat
      </Button>
      {reasonDock}
    </section>
  )
}

function AnswerStatus({ decision }: { decision: WaitingDecision }) {
  const { viewer } = useDecisionAnswers()
  const failure = entryOf(viewer.failures, decision.item)
  if (useWaitingAnswer(decision))
    return (
      <span role="status" className="decisions-view-waiting" data-decisions-waiting="">
        {waitingForTurn}
      </span>
    )
  return failure && failure !== "sent" ? (
    <span role="status" className="decisions-view-failure" data-decisions-failure="">
      {failureWords[failure]}
    </span>
  ) : null
}

function AcceptAll({
  decisions,
  answerable,
  sending,
  onSend,
}: {
  decisions: readonly WaitingDecision[]
  answerable: (each: WaitingDecision) => boolean
  sending: Readonly<Record<string, string>>
  onSend: (chosen: readonly WaitingDecision[]) => void
}) {
  const [ticked, setTicked] = useState<readonly string[]>(() =>
    decisions
      .filter((each) => acceptedByDefault(each) && answerable(each))
      .map((each) => each.ask.askId),
  )
  const busy = decisions.some((each) => entryOf(sending, each.sessionId) !== undefined)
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
      <p className="decisions-view-ask">Easy-to-undo ones are ticked.</p>
      <CheckboxList
        aria-labelledby="accept-all"
        value={ticked}
        disabled={busy}
        onValueChange={setTicked}
        options={decisions.map((each) => {
          const choice = suggested(each.ask)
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
                <AnswerStatus decision={each} />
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
