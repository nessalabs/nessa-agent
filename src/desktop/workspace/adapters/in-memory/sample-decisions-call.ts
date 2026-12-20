import type { DecisionsCallSource } from "../../application/ports"
import {
  callIdle,
  callNext,
  type CallAct,
  type CallActAnswer,
  type CallEvent,
  type CallState,
} from "../../model/decisions-call"

export interface CallScriptStep {
  readonly afterMs: number
  readonly heard?: string
  readonly act?: CallAct
}

const answerWords: Readonly<Record<CallActAnswer, string>> = {
  opened: "Here it is.",
  filled: "Filled in. Say send, or pick another.",
  held: "Sending. Say undo in the next few seconds to take it back.",
  undone: "Undone. Nothing was sent; it is back in your list.",
  "already-sent": "That one was already sent. Want me to send a change?",
  moved: "Next one.",
  "easy-only":
    "That one is hard to undo, so I filled it in. Press Enter to send it yourself.",
  "nothing-filled": "Nothing is picked yet.",
  "nothing-held": "Nothing is waiting to send.",
  "no-such-choice": "There is no option like that.",
  "not-by-voice": "That one needs you on the page.",
  gone: "That question is no longer waiting.",
  locked: "That one is already decided.",
}

export function sampleDecisionsCall({
  after,
  elapsed,
  script = [],
  dictated = "The agent has the wrong release date; it is Monday, not Friday.",
}: {
  after: (ms: number, run: () => void) => () => void
  elapsed: () => number
  script?: readonly CallScriptStep[]
  dictated?: string
}): DecisionsCallSource {
  let state: CallState = callIdle
  let handler: ((act: CallAct) => CallActAnswer) | undefined
  let cancels: (() => void)[] = []
  const listeners = new Set<() => void>()
  const apply = (event: CallEvent) => {
    const next = callNext(state, event)
    if (next === state) return
    state = next
    listeners.forEach((listener) => listener())
  }
  const say = (text: string) => apply({ kind: "line", line: { who: "voice", text } })
  const run = (act: CallAct) => {
    const answer = handler?.(act)
    if (answer) say(answerWords[answer])
  }
  const later = (ms: number, step: () => void) => {
    cancels.push(after(ms, step))
  }
  return {
    start: () => {
      if (state.phase !== "idle" && state.phase !== "dropped")
        return Promise.resolve("started")
      apply({ kind: "connecting" })
      later(400, () => {
        apply({ kind: "live", atMs: elapsed() })
        say("I'm here. I'll read each decision, and you tell me what to do.")
        script.forEach((step) =>
          later(step.afterMs, () => {
            if (step.heard)
              apply({ kind: "line", line: { who: "you", text: step.heard } })
            if (step.act) run(step.act)
          }),
        )
      })
      return Promise.resolve("started")
    },
    end: () => {
      cancels.forEach((cancel) => cancel())
      cancels = []
      apply({ kind: "ended" })
    },
    read: () => state,
    subscribe: (listener) => {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
    onAct: (next) => {
      handler = next
      return () => {
        if (handler === next) handler = undefined
      }
    },
    tell: (notice) => {
      switch (notice.kind) {
        case "showing":
          say(notice.question)
          return
        case "added":
          say(`New decision: ${notice.question}`)
          return
        case "answered-elsewhere":
          say(`Answered elsewhere: ${notice.question}`)
          return
        case "queue":
          return
        case "held":
          say(`Sending ${notice.words}.`)
          return
        case "sent":
          say("Sent.")
          return
        case "not-sent":
          say("That one did not go through. It is back on the page.")
          return
        case "undone":
          say(answerWords.undone)
          return
      }
    },
    dictate: () => {
      let open = true
      return {
        stop: () => Promise.resolve(open ? ((open = false), dictated) : ""),
        cancel: () => {
          open = false
        },
      }
    },
  }
}
