import type { DecisionsCallSource } from "../../workspace/application/ports"
import {
  callIdle,
  callLive,
  type CallAct,
  type CallActAnswer,
  type CallLine,
  type CallNotice,
  type CallPhase,
  type CallState,
} from "../../workspace/model/decisions-call"
import type { VoiceController, VoiceSnapshot } from "../application/voice-controller"

function mapPhase(snapshot: VoiceSnapshot): CallPhase {
  if (!snapshot.decisionsCall) return "idle"
  switch (snapshot.phase) {
    case "connecting":
      return "connecting"
    case "speaking":
      return "speaking"
    case "listening":
    case "working":
    case "paused":
      return "listening"
    case "dropped":
    case "failed":
      return "dropped"
    case "idle":
      return "idle"
  }
}

function mapLines(snapshot: VoiceSnapshot): readonly CallLine[] {
  if (!snapshot.decisionsCall) return []
  return snapshot.transcript.map((line) => ({
    who: line.who === "person" ? "you" : "voice",
    text: line.text,
  }))
}

function noticeLine(notice: CallNotice): string | null {
  switch (notice.kind) {
    case "showing":
      return `Now showing: ${notice.question} [askId: ${notice.askId}]`
    case "added":
      return notice.brief
        ? `New decision [askId: ${notice.askId}]:\n${notice.brief}`
        : `New decision: ${notice.question} [askId: ${notice.askId}]`
    case "answered-elsewhere":
      return `Answered elsewhere: ${notice.question} [askId: ${notice.askId}]`
    case "held":
      return `Held: ${notice.words} [askId: ${notice.askId}]`
    case "sent":
      return `Sent: [askId: ${notice.askId}]`
    case "not-sent":
      return `Not sent: [askId: ${notice.askId}]`
    case "undone":
      return `Undone: [askId: ${notice.askId}]`
    case "queue":
      return null
  }
}

export function voiceDecisionsCallAdapter({
  controller,
  elapsed,
  start = (session) => controller.startDecisions(session),
}: {
  controller: VoiceController
  elapsed: () => number
  start?: (
    session: import("../application/ports").VoiceDecisionsSession,
  ) => Promise<"started" | "refused" | "unavailable">
}): DecisionsCallSource {
  let handler: ((act: CallAct) => CallActAnswer) | undefined
  let startedAtMs: number | undefined
  let cached: CallState = callIdle

  const project = (): CallState => {
    const snapshot = controller.snapshot()
    const phase = mapPhase(snapshot)
    if (callLive({ phase })) {
      startedAtMs ??= elapsed()
    } else if (phase === "idle" || phase === "connecting") {
      startedAtMs = undefined
    }
    const lines = mapLines(snapshot)
    const notice = phase === "dropped" ? (snapshot.notice ?? undefined) : undefined
    if (
      cached.phase === phase &&
      cached.startedAtMs === startedAtMs &&
      cached.notice === notice &&
      cached.lines.length === lines.length &&
      cached.lines.every(
        (each, at) => each.who === lines[at]?.who && each.text === lines[at]?.text,
      )
    ) {
      return cached
    }
    cached = {
      phase,
      ...(startedAtMs === undefined ? {} : { startedAtMs }),
      lines,
      ...(notice === undefined ? {} : { notice }),
    }
    return cached
  }

  return {
    start: () =>
      start({
        act: (act) => handler?.(act) ?? "gone",
        active: () => handler !== undefined,
      }),
    end: () => {
      if (controller.snapshot().decisionsCall) controller.end()
    },
    read: () => project(),
    subscribe: (listener) => controller.subscribe(listener),
    onAct: (next) => {
      handler = next
      return () => {
        if (handler === next) handler = undefined
      }
    },
    tell: (notice) => {
      const line = noticeLine(notice)
      if (line) controller.tellDecisions(line)
      if (
        notice.kind === "sent" ||
        notice.kind === "not-sent" ||
        notice.kind === "undone"
      )
        controller.answerSettled(notice.askId)
    },
  }
}
