import { useEffect, useRef, useState } from "react"
import { useElapsed, useNow } from "../../../../clock"
import { Button } from "@nessa-ui/react/button"
import { Kbd } from "@nessa-ui/react/kbd"
import { DesktopIcon } from "../../../ui/icons"
import { useWorkspaceStore } from "../../adapters/store/hooks"
import { selectWaitingDecisions } from "../../adapters/store/selectors"
import {
  callClock,
  callLive,
  callOn,
  voiceFillable,
  voiceIntro,
  voiceMaySend,
  type CallAct,
  type CallActAnswer,
} from "../../model/decisions-call"
import { canSend, entryOf, locked } from "../../model/decisions-viewer"
import { answerText, type WaitingDecision } from "../../model/waiting-decisions"
import { useDecisionAnswers } from "./decision-answers"
import { useCallSource, useCallState } from "./decision-ports"

export function useTalk() {
  const source = useCallSource()
  const state = useCallState()
  const toggle = () => {
    if (!source) return
    if (callOn(state)) source.end()
    else void source.start()
  }
  return source ? { state, toggle, on: callOn(state) } : undefined
}

export function TalkThroughButton() {
  const talk = useTalk()
  if (!talk) return null
  const label = talk.on ? "In a call" : "Talk through"
  return (
    <Button
      variant="plain"
      size="28"
      className="decisions-talk-through"
      aria-pressed={talk.on}
      aria-label={talk.on ? "End the call (V)" : "Talk through your decisions (V)"}
      title={talk.on ? "End the call (V)" : "Talk through your decisions (V)"}
      data-decisions-talk-through={talk.on ? "on" : ""}
      onClick={talk.toggle}
    >
      <DesktopIcon name="microphone" />
      <span>{label}</span>
    </Button>
  )
}

export function useTalkBridge({
  front,
  onLater,
}: {
  front: WaitingDecision | undefined
  onLater: (askId: string) => void
}) {
  const source = useCallSource()
  const state = useCallState()
  const store = useWorkspaceStore()
  const { change, read, hold, unhold } = useDecisionAnswers()
  const latest = useRef({ change, read, hold, unhold, onLater })
  latest.current = { change, read, hold, unhold, onLater }
  const live = callLive(state)

  useEffect(() => {
    if (!source) return
    return source.onAct((act: CallAct): CallActAnswer => {
      const { change, read, hold, unhold, onLater } = latest.current
      const listed = selectWaitingDecisions(store.getState())
      const viewer = read()
      if (act.kind === "undo") {
        if (!viewer.held) return "nothing-held"
        unhold(viewer.held.item)
        return "undone"
      }
      const decision = listed.find((each) => each.ask.askId === act.askId)
      if (!decision) return "gone"
      if (act.kind === "open") {
        change({ type: "go", askId: act.askId, listed })
        return "opened"
      }
      if (act.kind === "later") {
        onLater(act.askId)
        return "moved"
      }
      if (locked(viewer, decision)) return "locked"
      if (act.kind === "fill") {
        const refused = voiceFillable(decision, act.choice)
        if (refused) return refused
        const { before, after } = change({
          type: "draft",
          askId: act.askId,
          draft: {
            choice: act.choice,
            fromCall: true,
            ...(act.note ? { note: act.note } : {}),
          },
        })
        return after === before ? "locked" : "filled"
      }
      if (act.kind === "rethink") {
        if (decision.page !== undefined) return "not-by-voice"
        change({
          type: "draft",
          askId: act.askId,
          draft: { own: act.reason, rethink: true, fromCall: true },
        })
        return "filled"
      }
      const draft = entryOf(viewer.drafts, act.askId)
      if (!draft || !("choice" in draft) || !draft.fromCall) return "nothing-filled"
      if (!voiceMaySend(decision, draft.choice)) return "easy-only"
      const text = answerText(decision.ask, draft)
      if (!text || !canSend(viewer, listed, decision.sessionId, decision.item))
        return "locked"
      hold(decision, text)
      return "held"
    })
  }, [source, store])

  const shownAsk = live ? front?.ask.askId : undefined
  const intro = live && front ? voiceIntro(front) : undefined
  useEffect(() => {
    if (!source || !shownAsk || intro === undefined) return
    source.tell({ kind: "showing", askId: shownAsk, question: intro })
  }, [source, shownAsk, intro])
}

function CallClock({ live }: { live: boolean }) {
  const elapsed = useElapsed()
  useNow(1000)
  const [since, setSince] = useState<number>()
  useEffect(() => {
    setSince(live ? elapsed() : undefined)
  }, [live, elapsed])
  return (
    <span className="decisions-talk-clock" aria-hidden="true">
      {callClock(since, since === undefined ? 0 : elapsed())}
    </span>
  )
}

function Wave({ speaking }: { speaking: boolean }) {
  return (
    <span
      className="decisions-talk-wave"
      data-speaking={speaking || undefined}
      aria-hidden="true"
    >
      <i />
      <i />
      <i />
      <i />
      <i />
    </span>
  )
}

export type TalkPillView =
  | { readonly kind: "listening" }
  | { readonly kind: "filled"; readonly label: string; readonly note?: string }
  | { readonly kind: "held"; readonly words: string; readonly back?: true }

export function TalkPill({
  view,
  transcriptOpen,
  sendDisabled,
  onSend,
  onUndo,
  onTranscript,
}: {
  view: TalkPillView
  transcriptOpen: boolean
  sendDisabled: boolean
  onSend: () => void
  onUndo: () => void
  onTranscript: () => void
}) {
  const talk = useTalk()
  if (!talk) return null
  const { state } = talk
  const status =
    state.phase === "connecting"
      ? "Connecting…"
      : state.phase === "speaking"
        ? "Talking through your decisions"
        : "Listening…"
  return (
    <div
      className="decision-pill decisions-talk-pill"
      data-decision-pill="talk"
      data-talk={view.kind}
    >
      <span className="decisions-talk-live">
        <Wave speaking={state.phase === "speaking"} />
        <CallClock live={callLive(state)} />
      </span>
      {view.kind === "held" ? (
        <>
          <span className="decision-pill-held" role="status" data-decisions-held="">
            <span>
              {view.back ? "Sending back" : "Sent"} · <b>{view.words}</b>
            </span>
          </span>
          <Button
            variant="plain"
            size="28"
            className="decision-pill-undo"
            data-decisions-undo=""
            onClick={onUndo}
          >
            Undo
          </Button>
          <span className="decisions-talk-hint">or say “undo”</span>
        </>
      ) : view.kind === "filled" ? (
        <Button
          className="decision-pill-go decisions-talk-send"
          disabled={sendDisabled}
          data-decisions-send=""
          onClick={onSend}
        >
          <span className="decision-pill-go-words">
            Send <b>{view.label}</b>
            {view.note ? (
              <span className="decisions-talk-note">. {view.note}</span>
            ) : null}
          </span>
          <Kbd aria-hidden="true">↵</Kbd>
        </Button>
      ) : (
        <span className="decisions-talk-status" role="status">
          {status}
        </span>
      )}
      <span className="decision-pill-sep" aria-hidden="true" />
      <Button
        variant="plain"
        size="icon-sm"
        className="decision-pill-icon"
        aria-label="Transcript"
        aria-expanded={transcriptOpen}
        aria-controls="decisions-transcript"
        data-decisions-transcript-toggle=""
        onClick={onTranscript}
      >
        <DesktopIcon name="transcriptDetailed" />
      </Button>
      <Button
        variant="plain"
        size="28"
        className="decisions-talk-end"
        aria-label="End the call (V)"
        data-decisions-end-call=""
        onClick={talk.toggle}
      >
        <DesktopIcon name="endCall" />
        <span>End</span>
      </Button>
    </div>
  )
}

export function Transcript({ onClose }: { onClose: () => void }) {
  const state = useCallState()
  const end = useRef<HTMLDivElement>(null)
  const count = state.lines.length
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" })
  }, [count])
  return (
    <aside
      id="decisions-transcript"
      className="decisions-transcript"
      aria-label="Transcript"
      data-decisions-transcript=""
    >
      <header className="decisions-transcript-head">
        <span>Transcript</span>
        <Button
          variant="plain"
          size="icon-sm"
          aria-label="Close the transcript"
          onClick={onClose}
        >
          <DesktopIcon name="close" />
        </Button>
      </header>
      <div className="decisions-transcript-lines" aria-live="polite">
        {state.lines.length === 0 ? (
          <p className="decisions-transcript-empty">
            {callOn(state) ? "Nothing said yet." : "The call has ended."}
          </p>
        ) : (
          state.lines.map((line, at) => (
            <p key={at} className="decisions-transcript-line" data-who={line.who}>
              <span className="decisions-transcript-who">
                {line.who === "voice" ? "Voice" : "You"}
              </span>
              <span>{line.text}</span>
            </p>
          ))
        )}
        <div ref={end} />
      </div>
    </aside>
  )
}
