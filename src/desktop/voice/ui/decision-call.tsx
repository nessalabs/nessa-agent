import { useCallback } from "react"
import { useWorkspaceStore } from "../../workspace/adapters/store/hooks"
import { selectWaitingDecisions } from "../../workspace/adapters/store/selectors"
import { entryOf } from "../../workspace/model/decisions-viewer"
import {
  useDecisions,
  useDecisionSource,
} from "../../workspace/ui/chrome/decisions-source"
import {
  useDecisionAnswersIfAny,
  type DecisionAnswers,
} from "../../workspace/ui/decisions/decision-answers"
import { Button } from "@nessa-ui/react/button"
import { DesktopIcon } from "../../ui/icons"
import type { PickOutcome, VoiceDecision, VoicePick } from "../application/ports"
import type { VoiceSnapshot } from "../application/voice-controller"
import { useVoiceController, useVoiceSnapshot, useVoiceStart } from "./voice-context"
import "../../workspace/ui/decisions/decisions-accent.css"
import "./decision-call.css"

export type DecisionCallPhase =
  "idle" | "connecting" | "listening" | "reading" | "speaking" | "dropped"

export interface DecisionCallView {
  readonly phase: DecisionCallPhase
  readonly status: string
}

export function decisionCallView(
  snapshot: VoiceSnapshot | undefined,
  askId: string,
): DecisionCallView {
  if (!snapshot || snapshot.askId !== askId) return { phase: "idle", status: "" }
  switch (snapshot.phase) {
    case "connecting":
      return { phase: "connecting", status: "Connecting…" }
    case "listening":
      return { phase: "listening", status: "Listening" }
    case "paused":
      return { phase: "listening", status: "Paused" }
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

function windowDecision(
  store: Store,
  answers: DecisionAnswers,
  sessionId: string,
  askId: string,
  hold: () => Promise<void>,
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
      const draft =
        "choice" in pick
          ? { choice: pick.choice - 1, fromCall: true as const }
          : { own: pick.own, fromCall: true as const }
      const { before, after } = answers.change({ type: "draft", askId, draft })
      return after === before ? "locked" : "filled"
    },
    decided() {
      if (waiting()) return null
      const answered = answers.read().answered.find((each) => each.item === askId)
      const words = answered?.rows.map((row) => row.answer).filter((text) => text !== "")
      return words?.length ? words.join("; ") : "the question is no longer waiting."
    },
    onChange: (listener) => store.subscribe(listener),
    hold,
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
    const hold = async () => {
      if (!autoPickDue || !source) return
      await source.pauseAutoPick(sessionId, askId, true)
      retry?.()
    }
    start(sessionId, windowDecision(store, answers, sessionId, askId, hold))
  }, [
    controller,
    start,
    answers,
    live,
    sessionId,
    askId,
    store,
    autoPickDue,
    source,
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
  if (!call) return null
  const { view, live, toggle } = call
  const label = live
    ? `End call (${view.status})`
    : view.phase === "dropped"
      ? `${view.status} Call again`
      : "Talk it through"
  return (
    <span className={`decision-call-toggle ${className}`} data-phase={view.phase}>
      <Button
        variant="plain"
        size="icon-sm"
        aria-label={label}
        title={label}
        aria-pressed={live}
        data-decision-talk=""
        onClick={toggle}
      >
        <DesktopIcon name="voice" />
      </Button>
      <span className="sr-only" role="status">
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

export function useChosenOnCall(askId: string): number | undefined {
  const draft = entryOf(useDecisionAnswersIfAny()?.viewer.drafts ?? {}, askId)
  return draft && "choice" in draft && draft.fromCall ? draft.choice : undefined
}
