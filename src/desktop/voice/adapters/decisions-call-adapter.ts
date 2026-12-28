import type { DecisionsCallSource, Dictation } from "../../workspace/application/ports"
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

interface SpeechRecognitionAlternativeLike {
  readonly transcript?: string
}

interface SpeechRecognitionResultLike {
  readonly 0?: SpeechRecognitionAlternativeLike
}

interface SpeechRecognitionEventLike {
  readonly results?: ArrayLike<SpeechRecognitionResultLike>
}

interface SpeechRecognitionLike {
  continuous: boolean
  interimResults: boolean
  onresult: ((event: SpeechRecognitionEventLike) => void) | null
  onerror: (() => void) | null
  onend: (() => void) | null
  start(): void
  stop(): void
  abort(): void
}

type SpeechRecognitionCtor = new () => SpeechRecognitionLike

function browserSpeechRecognition(): SpeechRecognitionCtor | null {
  const host = globalThis as unknown as {
    SpeechRecognition?: SpeechRecognitionCtor
    webkitSpeechRecognition?: SpeechRecognitionCtor
  }
  return host.SpeechRecognition ?? host.webkitSpeechRecognition ?? null
}

function browserDictation(): Dictation {
  const Ctor = browserSpeechRecognition()
  if (!Ctor) {
    return {
      stop: () => Promise.resolve(""),
      cancel: () => {},
    }
  }
  const recognition = new Ctor()
  recognition.continuous = true
  recognition.interimResults = false
  const parts: string[] = []
  let ended = false
  let resolveStop: ((text: string) => void) | null = null
  const finish = () => {
    ended = true
    const text = parts.join(" ").trim()
    resolveStop?.(text)
    resolveStop = null
  }
  recognition.onresult = (event) => {
    const results = event.results
    if (!results) return
    parts.length = 0
    for (let i = 0; i < results.length; i++) {
      const piece = results[i]?.[0]?.transcript?.trim()
      if (piece) parts.push(piece)
    }
  }
  recognition.onerror = finish
  recognition.onend = finish
  try {
    recognition.start()
  } catch {
    ended = true
  }
  return {
    stop: () => {
      if (ended) return Promise.resolve(parts.join(" ").trim())
      return new Promise<string>((resolve) => {
        resolveStop = resolve
        try {
          recognition.stop()
        } catch {
          finish()
        }
      })
    },
    cancel: () => {
      resolveStop = null
      if (!ended) {
        ended = true
        try {
          recognition.abort()
        } catch {
          return
        }
      }
    },
  }
}

export function voiceDecisionsCallAdapter({
  controller,
  elapsed,
  start = (session) => controller.startDecisions(session),
  dictate = browserDictation,
}: {
  controller: VoiceController
  elapsed: () => number
  start?: (
    session: import("../application/ports").VoiceDecisionsSession,
  ) => Promise<"started" | "refused" | "unavailable">
  dictate?: () => Dictation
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
    dictate: () => dictate(),
  }
}
