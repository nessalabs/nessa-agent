import { useEffect, useRef } from "react"
import { useElapsed, useNow } from "../../../../clock"
import { voiceCallOpen } from "../../../voice/model/phase"
import { useVoiceSnapshot } from "../../../voice/ui/voice-context"
import { Button } from "@nessa-ui/react/button"
import { Kbd } from "@nessa-ui/react/kbd"
import { DesktopIcon } from "../../../ui/icons"
import { useWorkspaceSelector, useWorkspaceStore } from "../../adapters/store/hooks"
import { selectWaitingDecisions } from "../../adapters/store/selectors"
import {
  byVoice,
  callClock,
  callLive,
  callOn,
  voiceDecisionBrief,
  voiceFillable,
  voiceIntro,
  voiceMaySend,
  type CallAct,
  type CallActAnswer,
} from "../../model/decisions-call"
import { canSend, entryOf, locked } from "../../model/decisions-viewer"
import { answerText, type WaitingDecision } from "../../model/waiting-decisions"
import { useDecisionAnswers, useDecisionAnswersIfAny } from "./decision-answers"
import { HeldParts } from "./decision-pill"
import { useCallSource, useCallState } from "./decision-ports"

export function useChosenOnCall(askId: string): number | undefined {
  const draft = entryOf(useDecisionAnswersIfAny()?.viewer.drafts ?? {}, askId)
  return draft && "choice" in draft && draft.fromCall ? draft.choice : undefined
}

export function useTalk() {
  const source = useCallSource()
  const state = useCallState()
  const chatCall = useChatCallOpen()
  const toggle = () => {
    if (!source) return
    if (callOn(state)) source.end()
    else if (!chatCall) void source.start()
  }
  return source ? { state, toggle, on: callOn(state), chatCall } : undefined
}

function useChatCallOpen(): boolean {
  const snapshot = useVoiceSnapshot()
  return (
    snapshot !== undefined && !snapshot.decisionsCall && voiceCallOpen(snapshot.phase)
  )
}

export function TalkThroughButton() {
  const talk = useTalk()
  if (!talk) return null
  const label = talk.on ? "In a call" : "Talk through"
  const blocked = !talk.on && talk.chatCall
  const title = talk.on
    ? "End the call (V)"
    : blocked
      ? "A chat call is on. End it to talk through your decisions."
      : "Talk through your decisions (V)"
  return (
    <Button
      variant="plain"
      size="28"
      className="decisions-talk-through"
      aria-pressed={talk.on}
      disabled={blocked}
      aria-label={title}
      title={title}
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
  onOpen,
}: {
  front: WaitingDecision | undefined
  onLater: (askId: string) => void
  onOpen: (askId: string) => boolean
}) {
  const source = useCallSource()
  const state = useCallState()
  const store = useWorkspaceStore()
  const listed = useWorkspaceSelector(selectWaitingDecisions)
  const { viewer, change, read, hold, unhold } = useDecisionAnswers()
  const quiet = useRef<{ hold?: string; undo?: string }>({})
  const heldAsk = useRef<{ readonly item: string; readonly askId: string } | undefined>(
    undefined,
  )
  const sending = useRef<ReadonlyMap<string, string>>(new Map())
  const sentAsks = useRef<Set<string>>(new Set())
  const latest = useRef({ change, read, hold, unhold, onLater, onOpen })
  latest.current = { change, read, hold, unhold, onLater, onOpen }
  const live = callLive(state)
  const chatCall = useChatCallOpen()
  const on = callOn(state)
  useEffect(() => {
    if (source && chatCall && on) source.end()
  }, [source, chatCall, on])
  const onNow = useRef(on)
  onNow.current = on
  useEffect(() => {
    if (!source) return
    return () => {
      if (onNow.current) source.end()
    }
  }, [source])

  useEffect(() => {
    if (!source) return
    return source.onAct((act: CallAct): CallActAnswer => {
      const { change, read, hold, unhold, onLater, onOpen } = latest.current
      const currentListed = selectWaitingDecisions(store.getState())
      const currentViewer = read()
      if (act.kind === "undo") {
        const held = currentViewer.held
        const named = heldAsk.current
        if (held && named?.item === held.item && named.askId === act.askId) {
          quiet.current.undo = held.item
          unhold(held.item)
          return "undone"
        }
        const alreadySent =
          sentAsks.current.has(act.askId) ||
          currentViewer.answered.some((each) => each.item === act.askId) ||
          entryOf(currentViewer.going, act.askId) !== undefined ||
          entryOf(currentViewer.messages, act.askId) !== undefined ||
          Object.values(currentViewer.flights).includes(act.askId)
        return alreadySent ? "already-sent" : "nothing-held"
      }
      const decision = currentListed.find((each) => each.ask.askId === act.askId)
      if (!decision) return "gone"
      if (act.kind === "open") {
        return onOpen(act.askId) ? "opened" : "gone"
      }
      if (act.kind === "later") {
        onLater(act.askId)
        return "moved"
      }
      if (locked(currentViewer, decision)) return "locked"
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
      if (act.kind === "fill-own") {
        if (!byVoice(decision)) return "not-by-voice"
        const { before, after } = change({
          type: "draft",
          askId: act.askId,
          draft: { own: act.text, fromCall: true },
        })
        return after === before ? "locked" : "filled"
      }
      if (act.kind === "rethink") {
        if (!byVoice(decision)) return "not-by-voice"
        const { before, after } = change({
          type: "draft",
          askId: act.askId,
          draft: { own: act.reason, rethink: true, fromCall: true },
        })
        return after === before ? "locked" : "filled"
      }
      const draft = entryOf(currentViewer.drafts, act.askId)
      if (!draft || !("choice" in draft) || !draft.fromCall) return "nothing-filled"
      if (!voiceMaySend(decision, draft.choice)) return "easy-only"
      const text = answerText(decision.ask, draft)
      if (
        !text ||
        currentViewer.held !== undefined ||
        !canSend(currentViewer, currentListed, decision.sessionId, decision.item)
      )
        return "locked"
      quiet.current.hold = decision.item
      if (
        hold(decision, text, {
          choice: draft.choice,
          spoken: true,
          ...(act.grantId ? { voiceGrantId: act.grantId } : {}),
        })
      ) {
        sending.current = new Map(sending.current).set(decision.item, act.askId)
        return "held"
      }
      quiet.current.hold = undefined
      return "locked"
    })
  }, [source, store])

  const held = viewer.held
  useEffect(() => {
    const was = heldAsk.current
    if (was && held?.item !== was.item) {
      heldAsk.current = undefined
      const going =
        viewer.answered.some((each) => each.item === was.item) ||
        entryOf(viewer.going, was.item) !== undefined ||
        entryOf(viewer.messages, was.item) !== undefined ||
        Object.values(viewer.flights).includes(was.item)
      if (going) sentAsks.current.add(was.askId)
      const told = going || quiet.current.undo === was.item
      quiet.current.undo = undefined
      if (source && live && !told) source.tell({ kind: "undone", askId: was.askId })
    }
    if (!held || held.item === was?.item) return
    const askId = selectWaitingDecisions(store.getState()).find(
      (each) => each.item === held.item,
    )?.ask.askId
    heldAsk.current = askId ? { item: held.item, askId } : undefined
    if (askId) sending.current = new Map(sending.current).set(held.item, askId)
    const told = quiet.current.hold === held.item
    quiet.current.hold = undefined
    if (source && live && askId && !told)
      source.tell({ kind: "held", askId, words: held.text })
  }, [
    held,
    source,
    live,
    store,
    viewer.answered,
    viewer.going,
    viewer.messages,
    viewer.flights,
  ])

  useEffect(() => {
    const next = new Map(sending.current)
    for (const [item, askId] of next) {
      if (
        held?.item === item ||
        entryOf(viewer.going, item) !== undefined ||
        Object.values(viewer.flights).includes(item) ||
        (viewer.unsure.includes(item) &&
          !viewer.answered.some((each) => each.item === item))
      )
        continue
      next.delete(item)
      if (!source || !live) continue
      if (viewer.answered.some((each) => each.item === item)) {
        sentAsks.current.add(askId)
        source.tell({ kind: "sent", askId })
      } else if (entryOf(viewer.failures, item) !== undefined) {
        source.tell({ kind: "not-sent", askId })
      }
    }
    sending.current = next
  }, [
    held,
    source,
    live,
    viewer.going,
    viewer.flights,
    viewer.answered,
    viewer.failures,
    viewer.unsure,
  ])

  const knownAsks = useRef<Map<string, string> | null>(null)
  useEffect(() => {
    if (!source || !on) {
      knownAsks.current = null
      sentAsks.current.clear()
      return
    }
    const current = new Map<string, string>()
    const briefs = new Map<string, string>()
    for (const each of listed) {
      if (!each.page) {
        current.set(each.ask.askId, voiceIntro(each))
        briefs.set(each.ask.askId, voiceDecisionBrief(each))
      }
    }
    const previous = knownAsks.current
    if (previous === null) {
      knownAsks.current = current
      return
    }
    if (!live) return
    knownAsks.current = current
    for (const [askId, question] of current) {
      if (!previous.has(askId)) {
        const brief = briefs.get(askId)
        source.tell({ kind: "added", askId, question, ...(brief ? { brief } : {}) })
      }
    }
    for (const [askId, question] of previous) {
      if (current.has(askId)) continue
      const answeredHere =
        sentAsks.current.has(askId) ||
        viewer.answered.some((each) => each.item === askId) ||
        entryOf(viewer.going, askId) !== undefined ||
        entryOf(viewer.messages, askId) !== undefined ||
        Object.values(viewer.flights).includes(askId) ||
        heldAsk.current?.askId === askId ||
        Array.from(sending.current.values()).includes(askId)
      if (!answeredHere) {
        source.tell({ kind: "answered-elsewhere", askId, question })
      }
    }
  }, [
    source,
    on,
    live,
    listed,
    viewer.answered,
    viewer.going,
    viewer.messages,
    viewer.flights,
  ])

  const shownAsk = live ? front?.ask.askId : undefined
  const intro = live && front ? voiceIntro(front) : undefined
  useEffect(() => {
    if (!source || !shownAsk || intro === undefined) return
    source.tell({ kind: "showing", askId: shownAsk, question: intro })
  }, [source, shownAsk, intro])
}

function CallClock({ sinceMs }: { sinceMs: number | undefined }) {
  const elapsed = useElapsed()
  useNow(1000)
  return (
    <span className="decisions-talk-clock" aria-hidden="true">
      {callClock(sinceMs, sinceMs === undefined ? 0 : elapsed())}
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
      data-talk-phase={state.phase}
    >
      <span className="decisions-talk-live">
        <Wave speaking={state.phase === "speaking"} />
        <CallClock sinceMs={callLive(state) ? state.startedAtMs : undefined} />
      </span>
      {view.kind === "held" ? (
        <>
          <HeldParts words={view.words} back={view.back === true} onUndo={onUndo} />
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

export function CallTranscript({ onClose }: { onClose: () => void }) {
  const state = useCallState()
  const end = useRef<HTMLDivElement>(null)
  const last = state.lines.at(-1)
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" })
  }, [last])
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
