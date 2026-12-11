/**
 * The voice call on one waiting decision: an icon that starts the call and
 * ends it, in the Decisions view's top bar and on the chat's decision card
 * (`design/features/desktop/decision-voice-call.md`, DVOICE-006). The call is
 * the window's one `VoiceController` call, about this decision; the person's
 * answer stays the Decisions viewer's, which a pick on the call only fills.
 */
import { useCallback } from "react"
import {
  useWorkspaceSelector,
  useWorkspaceStore,
} from "../../workspace/adapters/store/hooks"
import {
  selectSession,
  selectWaitingDecisions,
} from "../../workspace/adapters/store/selectors"
import { entryOf } from "../../workspace/model/decisions-viewer"
import { agentOf } from "../../workspace/model/workspace-index"
import {
  useDecisions,
  useDecisionSource,
} from "../../workspace/ui/chrome/decisions-source"
import {
  useDecisionAnswersIfAny,
  type DecisionAnswers,
} from "../../workspace/ui/decisions/decision-answers"
import { IconButton } from "../../ui/icon-button"
import type { PickOutcome, VoiceDecision, VoicePick } from "../application/ports"
import type { VoiceSnapshot } from "../application/voice-controller"
import { useVoiceController, useVoiceSnapshot, useVoiceStart } from "./voice-context"
import "./decision-call.css"

export type DecisionCallPhase =
  "idle" | "connecting" | "listening" | "reading" | "speaking" | "dropped"

/** The call as the toggle shows it for one decision. */
export interface DecisionCallView {
  readonly phase: DecisionCallPhase
  readonly status: string
}

/** What the toggle shows for `askId`, from the window's call. */
export function decisionCallView(
  snapshot: VoiceSnapshot | undefined,
  askId: string,
): DecisionCallView {
  if (!snapshot || snapshot.askId !== askId) return { phase: "idle", status: "" }
  switch (snapshot.phase) {
    case "connecting":
      return { phase: "connecting", status: "Connecting…" }
    case "listening":
    case "paused":
      return { phase: "listening", status: "Listening" }
    case "working":
      return { phase: "reading", status: "Reading" }
    case "speaking":
      return { phase: "speaking", status: "Speaking" }
    case "failed":
    case "dropped":
      return { phase: "dropped", status: snapshot.notice ?? "The call ended." }
    case "idle":
      return { phase: "idle", status: "" }
  }
}

type Store = ReturnType<typeof useWorkspaceStore>

/**
 * The decision the call is about, read from the window as it stands at each
 * question: the list says whether the ask still waits, and the viewer owns
 * the person's draft. A pick is the viewer's own `draft` event, which it
 * refuses once the answer is decided or going.
 */
function windowDecision(
  store: Store,
  answers: DecisionAnswers,
  sessionId: string,
  askId: string,
): VoiceDecision {
  const waiting = () =>
    selectWaitingDecisions(store.getState()).find(
      (each) => each.sessionId === sessionId && each.ask.askId === askId,
    )
  return {
    askId,
    pick(pick: VoicePick): PickOutcome {
      const decision = waiting()
      if (!decision) return "locked"
      if ("choice" in pick && decision.ask.choices[pick.choice - 1] === undefined)
        return "no_such_choice"
      const draft = "choice" in pick ? { choice: pick.choice - 1 } : { own: pick.own }
      const { before, after } = answers.change({ type: "draft", askId, draft })
      return after === before ? "locked" : "filled"
    },
    decided() {
      if (waiting()) return null
      const answered = answers.read().answered.find((each) => each.item === askId)
      const words = answered?.rows.map((row) => row.answer).filter((text) => text !== "")
      return words?.length ? words.join("; ") : "it was answered in the chat."
    },
    onChange: (listener) => store.subscribe(listener),
  }
}

function useDecisionCall(sessionId: string, askId: string) {
  const snapshot = useVoiceSnapshot()
  const controller = useVoiceController()
  const start = useVoiceStart()
  const answers = useDecisionAnswersIfAny()
  const store = useWorkspaceStore()
  const source = useDecisionSource()
  const read = useDecisions(sessionId)
  const retry = read.state === "none" ? undefined : read.retry
  const autoPickDue =
    read.state !== "none" &&
    read.decisions?.find((each) => each.ask.askId === askId)?.autoPick?.state === "due"
  const view = decisionCallView(snapshot, askId)
  const live = view.phase !== "idle" && view.phase !== "dropped"
  const toggle = useCallback(() => {
    if (!controller || !start || !answers) return
    if (live) {
      controller.end()
      return
    }
    // DVOICE-006: auto-pick waits while the person talks it through, and stays paused.
    if (autoPickDue && source)
      source
        .pauseAutoPick(sessionId, askId, true)
        .then(retry)
        .catch((error: unknown) => console.warn("Pausing auto-pick failed", error))
    start(sessionId, windowDecision(store, answers, sessionId, askId))
  }, [
    controller,
    start,
    answers,
    live,
    autoPickDue,
    source,
    sessionId,
    askId,
    store,
    retry,
  ])
  return controller && start && answers ? { view, live, toggle } : undefined
}

function CallToggle({
  sessionId,
  askId,
  className,
}: {
  sessionId: string
  askId: string
  className: string
}) {
  const call = useDecisionCall(sessionId, askId)
  const model = useWorkspaceSelector((state) => selectSession(state, sessionId)?.model)
  if (!call) return null
  const { view, live, toggle } = call
  const label = live
    ? `End call (${view.status})`
    : view.phase === "dropped"
      ? `${view.status} Call again`
      : "Talk it through"
  return (
    <span
      className={`decision-call-toggle ${className}`}
      data-phase={view.phase}
      data-agent={model ? agentOf(model) : "none"}
    >
      <IconButton
        icon="voice"
        label={label}
        size="md"
        shape="pill"
        aria-pressed={live}
        data-decision-talk=""
        onClick={toggle}
      />
      <span className="decision-call-status" role="status">
        {view.status}
      </span>
    </span>
  )
}

export function DecisionTalkButton({
  sessionId,
  askId,
}: {
  sessionId: string
  askId: string
}) {
  return <CallToggle sessionId={sessionId} askId={askId} className="decision-talk" />
}

export function DecisionCardTalk({
  sessionId,
  askId,
}: {
  sessionId: string
  askId: string
}) {
  return <CallToggle sessionId={sessionId} askId={askId} className="decision-card-talk" />
}

/**
 * The choice the call filled in for `askId`, by its index, while the
 * person's draft is still that choice; undefined otherwise.
 */
export function useChosenOnCall(askId: string): number | undefined {
  const snapshot = useVoiceSnapshot()
  const answers = useDecisionAnswersIfAny()
  const picked = snapshot?.askId === askId ? snapshot.picked : null
  if (!picked || !("choice" in picked) || !answers) return undefined
  const draft = entryOf(answers.viewer.drafts, askId)
  return draft && "choice" in draft && draft.choice === picked.choice - 1
    ? draft.choice
    : undefined
}
