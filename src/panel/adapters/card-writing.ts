import { isRunningTurn, type AssistantTurn } from "../../conversation"
import { piecesOf, readWritten, type Written } from "../../sketch"
import type { AppStore } from "../../store"

const CATCH_UP_MS = 2_000

export interface WrittenBlock {
  readonly id: string
  readonly written: Written
  readonly isOver: boolean
}

export interface WritingPlace {
  turns(): readonly string[]
  wrote(turn: string, block: WrittenBlock): void
}

interface Timers {
  setTimeout(run: () => void, ms: number): unknown
  clearTimeout(handle: unknown): void
}

interface Block {
  readonly lines: string
  readonly isOver: boolean
}

function blocksOf(turn: AssistantTurn): readonly Block[] {
  const mayBeCut = turn.status !== "completed"
  return turn.parts
    .flatMap((part, at) =>
      part.kind === "text"
        ? piecesOf(part.text, mayBeCut && at === turn.parts.length - 1)
        : [],
    )
    .filter((piece) => piece.kind === "screen")
}

export function cardWriting(store: AppStore, timers: Timers) {
  const turnsOf = (turnId: string) =>
    store
      .getState()
      .conversation.conversations.flatMap(({ turns }) =>
        turns.filter((turn) => turn.turnId === turnId),
      )
  const answerOf = (turnId: string) =>
    turnsOf(turnId).find((turn) => turn.from === "assistant")
  const isBehind = (turnId: string): boolean => {
    const answer = answerOf(turnId)
    return answer ? isRunningTurn(answer) : turnsOf(turnId).length > 0
  }

  return {
    follow(place: WritingPlace): () => void {
      const seen = new Map<
        string,
        { readonly answer: AssistantTurn; readonly blocks: readonly Block[] }
      >()
      return store.subscribe(() => {
        const turns = place.turns()
        for (const turn of seen.keys()) if (!turns.includes(turn)) seen.delete(turn)
        for (const turn of turns) {
          const answer = answerOf(turn)
          const before = seen.get(turn)
          if (!answer || before?.answer === answer) continue
          const blocks = blocksOf(answer)
          blocks.forEach(({ lines, isOver }, at) => {
            const was = before?.blocks[at]
            if (was?.lines === lines && was.isOver === isOver) return
            const written = readWritten(lines, isOver)
            place.wrote(turn, { id: `${turn}:${at}`, written, isOver })
          })
          seen.set(turn, { answer, blocks })
        }
      })
    },
    caughtUp(turnId: string): Promise<void> {
      if (!isBehind(turnId)) return Promise.resolve()
      return new Promise((resolve) => {
        const finish = () => {
          stop()
          timers.clearTimeout(timer)
          resolve()
        }
        const stop = store.subscribe(() => {
          if (!isBehind(turnId)) finish()
        })
        const timer = timers.setTimeout(finish, CATCH_UP_MS)
      })
    },
  }
}
