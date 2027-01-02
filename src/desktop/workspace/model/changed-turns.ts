import type { ChangeTotals } from "./changes"

export interface ChangedTurn {
  readonly turnId: string
  readonly changed: ChangeTotals | null
  readonly others: number
  readonly isWhole: boolean
}

export interface ChatTurns {
  readonly turns: readonly ChangedTurn[]
  readonly isKeeping: boolean
}

export interface TurnsState {
  readonly issued: number
  readonly applied: number
  readonly turns: readonly ChangedTurn[]
  readonly isKeeping: boolean
}

export const noTurns: TurnsState = {
  issued: 0,
  applied: 0,
  turns: [],
  isKeeping: false,
}

export type TurnsEvent =
  | { readonly kind: "read"; readonly ticket: number }
  | {
      readonly kind: "told"
      readonly ticket: number
      readonly told: ChatTurns
    }

export function stepTurns(state: TurnsState, event: TurnsEvent): TurnsState {
  switch (event.kind) {
    case "read":
      return event.ticket > state.issued ? { ...state, issued: event.ticket } : state
    case "told":
      return event.ticket === state.issued && event.ticket > state.applied
        ? { ...state, applied: event.ticket, ...event.told }
        : state
  }
}

export interface StandingTurn {
  readonly turn: ChangedTurn & { readonly changed: ChangeTotals }
  readonly isEarlier: boolean
}

export const isUnknown = ({ changed, isWhole }: ChangedTurn): boolean =>
  changed === null || (changed.files === 0 && !isWhole)

export function standingTurn(
  turns: readonly ChangedTurn[],
  latest: readonly string[],
): StandingTurn | null {
  if (!latest.includes(turns.at(-1)?.turnId ?? "")) return null
  for (let at = turns.length - 1; at >= 0; at--) {
    const turn = turns[at]
    if (!turn?.changed || isUnknown(turn)) return null
    if (turn.changed.files > 0)
      return {
        turn: { ...turn, changed: turn.changed },
        isEarlier: at < turns.length - 1,
      }
  }
  return null
}

export const turnWith = (
  turns: readonly ChangedTurn[],
  ids: readonly string[],
): ChangedTurn | undefined => turns.find((turn) => ids.includes(turn.turnId))
