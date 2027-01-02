import {
  atWork,
  type Transcript,
  type TurnMessage,
} from "../../workspace/model/transcript"
import {
  sendMessage,
  stopTurn,
  type StopOutcome,
} from "../../workspace/adapters/store/commands"
import { selectTranscript } from "../../workspace/adapters/store/selectors"
import { inputId, replyId } from "../../workspace/model/message-turn"
import type { DesktopStore } from "../../store"
import type {
  StopAnswer,
  TurnState,
  VoiceConversation,
  VoiceConversations,
} from "../application/ports"

const CONTEXT_TURNS = 6
const CONTEXT_CHARS = 600

function textOf(message: TurnMessage): string {
  return message.parts
    .flatMap((part) => (part.kind === "text" ? [part.text] : []))
    .join("\n")
    .trim()
}

function turnsOf(transcript: Transcript | undefined): TurnMessage[] {
  return (transcript?.messages ?? []).filter(
    (message): message is TurnMessage =>
      message.role === "user" || message.role === "agent",
  )
}

export function turnState(transcript: Transcript | undefined, turn: string): TurnState {
  const turns = turnsOf(transcript)
  const replies = turns.filter(
    (message) => message.id === replyId(turn) || message.splitAnswer?.turnId === turn,
  )
  if (replies.some((reply) => reply.working || reply.splitAnswer?.ended === false))
    return { kind: "open" }
  const split = replies.at(-1)?.splitAnswer?.turnId
  const marked =
    (split === undefined
      ? replies.at(-1)
      : turns.filter((message) => message.splitAnswer?.turnId === split).at(-1)) ??
    turns.find((message) => message.terminal && message.executionId === turn)
  const input = turns.find((message) => message.id === inputId(turn))
  if (!marked) {
    if (!input) return { kind: "absent" }
    if (input.waiting || atWork(transcript)) return { kind: "open" }
  }
  const terminal = marked?.terminal
  return {
    kind: "ended",
    reply: {
      text: replies.map(textOf).filter(Boolean).join("\n"),
      ended: !terminal
        ? "finished"
        : terminal.status === "cancelled"
          ? "stopped"
          : "failed",
    },
  }
}

export function recentTurnsOf(transcript: Transcript | undefined): string {
  return turnsOf(transcript)
    .slice(-CONTEXT_TURNS)
    .map((message) => {
      const text = textOf(message).replace(/\s+/g, " ").slice(0, CONTEXT_CHARS)
      return text ? `${message.role === "user" ? "Person" : "Agent"}: ${text}` : ""
    })
    .filter((line) => line !== "")
    .join("\n")
}

const stopAnswers: Record<StopOutcome, StopAnswer> = {
  sent: "stopped",
  "nothing-running": "nothing_running",
  refused: "could_not_stop",
  "not-asked": "could_not_stop",
  unknown: "unknown",
}

export function storeConversations(store: DesktopStore): VoiceConversations {
  return (sessionId: string): VoiceConversation => ({
    async send(text) {
      const turn = crypto.randomUUID()
      const outcome = await store.dispatch(
        sendMessage({
          sessionId,
          text,
          initiator: "person",
          messageId: turn,
          spoken: true,
        }),
      )
      return {
        turn,
        result:
          outcome === "sent"
            ? "sent"
            : outcome === "unknown" || outcome === "waiting"
              ? "unknown"
              : "not_sent",
      }
    },
    async stop() {
      return stopAnswers[
        await store.dispatch(stopTurn({ sessionId, initiator: "person" }))
      ]
    },
    recentTurns: () => recentTurnsOf(selectTranscript(store.getState(), sessionId)),
    turnState: (turn) => turnState(selectTranscript(store.getState(), sessionId), turn),
    onChange(listener) {
      let last = selectTranscript(store.getState(), sessionId)
      return store.subscribe(() => {
        const transcript = selectTranscript(store.getState(), sessionId)
        if (transcript === last) return
        last = transcript
        listener()
      })
    },
  })
}
