export type WorkChange = "add" | "undo"

export interface ChatWork {
  readonly into: string
  readonly canAdd: boolean
  readonly canUndo: boolean
  readonly combining: boolean
  readonly unsolved: readonly string[]
}

export type WorkObstacle =
  | "conflict"
  | "open-edits"
  | "other-repository"
  | "worktree-unfinished"
  | "worktree-unreadable"
  | "worktree-on-other-branch"
  | "branch-gone"
  | "branch-in-use"
  | "branch-moving"
  | "project-unfinished"
  | "being-set-up"
  | "at-work"
  | "not-taken"
  | "unconfirmed"
  | "unread"

export interface WorkRefusal {
  readonly why: WorkObstacle
  readonly files: readonly string[]
  readonly more: boolean
}

export const unconfirmed: WorkRefusal = { why: "unconfirmed", files: [], more: false }

export type WorkAnswer = WorkRefusal | "settled"

export interface WorkState {
  readonly work: ChatWork | null
  readonly latest: number
  readonly told: number
  readonly over: number
  readonly doing: WorkChange | null
  readonly refused: (WorkRefusal & { readonly change: WorkChange | null }) | null
}

export type WorkEvent =
  | { readonly kind: "read"; readonly ticket: number }
  | { readonly kind: "told"; readonly ticket: number; readonly work: ChatWork | null }
  | { readonly kind: "unread"; readonly ticket: number }
  | { readonly kind: "asked"; readonly change: WorkChange }
  | { readonly kind: "ended"; readonly answer: WorkAnswer }
  | { readonly kind: "looked" }

export const noWork: WorkState = {
  work: null,
  latest: 0,
  told: 0,
  over: 0,
  doing: null,
  refused: null,
}

export function canAsk(state: WorkState, change: WorkChange): boolean {
  if (state.doing !== null || state.work === null || state.work.combining) return false
  return change === "add" ? state.work.canAdd : state.work.canUndo
}

export function stepWork(state: WorkState, event: WorkEvent): WorkState {
  switch (event.kind) {
    case "read":
      return event.ticket > state.latest ? { ...state, latest: event.ticket } : state
    case "told":
      return event.ticket === state.latest
        ? {
            ...state,
            work: event.work,
            told: event.ticket,
            over: event.ticket,
            refused: isAnswered(state.refused, event.work) ? null : state.refused,
          }
        : state
    case "unread": {
      if (event.ticket !== state.latest) return state
      const over = { ...state, over: event.ticket }
      if (state.doing !== null || state.refused !== null) return over
      if (!state.work?.canAdd && !state.work?.canUndo) return over
      return { ...over, refused: { why: "unread", files: [], more: false, change: null } }
    }
    case "asked":
      return canAsk(state, event.change)
        ? { ...state, doing: event.change, refused: null }
        : state
    case "ended": {
      const { doing } = state
      if (doing === null) return state
      return {
        ...state,
        doing: null,
        refused: event.answer === "settled" ? null : { ...event.answer, change: doing },
      }
    }
    case "looked":
      return state.refused === null ? state : { ...state, refused: null }
  }
}

function isAnswered(refused: WorkState["refused"], work: ChatWork | null): boolean {
  if (refused?.why === "unread") return true
  if (refused?.why !== "unconfirmed" || work === null) return false
  return refused.change === "add" ? !work.canAdd : !work.canUndo
}

export const isCombining = ({ work, doing }: WorkState): boolean =>
  work !== null && work.combining && doing === null

export const isAdded = ({ work }: WorkState): boolean =>
  work !== null && work.canUndo && !work.canAdd

export function hasWork({ work, doing, refused }: WorkState): boolean {
  return (
    work !== null && (work.canAdd || work.canUndo || doing !== null || refused !== null)
  )
}
