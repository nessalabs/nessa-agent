export type SetupTrouble =
  | "tool-missing"
  | "lock-file-old"
  | "no-network"
  | "disk-full"
  | "took-too-long"
  | "nessa-stopped"
  | "unknown"

export type ChatSetup =
  | { readonly state: "asks" | "running" | "done"; readonly commands: readonly string[] }
  | {
      readonly state: "failed"
      readonly commands: readonly string[]
      readonly at: number
      readonly trouble: SetupTrouble
      readonly said: string
    }

export type SetupStep =
  | {
      readonly kind: "answer"
      readonly commands: readonly string[]
      readonly allows: boolean
    }
  | { readonly kind: "again" }
  | { readonly kind: "close" }

export type SetupAnswer = "done" | "changed-meanwhile" | "turned-off" | "not-taken"

export interface SetupState {
  readonly setup: ChatSetup | null
  readonly latest: number
  readonly newest: number
  readonly doing: SetupStep["kind"] | null
  readonly refused: Exclude<SetupAnswer, "done"> | null
}

export type SetupEvent =
  | { readonly kind: "read"; readonly ticket: number }
  | { readonly kind: "told"; readonly ticket: number; readonly setup: ChatSetup | null }
  | { readonly kind: "asked"; readonly step: SetupStep["kind"] }
  | { readonly kind: "ended"; readonly answer: SetupAnswer }
  | { readonly kind: "looked" }

export const noSetup: SetupState = {
  setup: null,
  latest: 0,
  newest: 0,
  doing: null,
  refused: null,
}

export function canStep(state: SetupState, step: SetupStep["kind"]): boolean {
  if (state.doing !== null) return false
  return state.setup?.state === (step === "answer" ? "asks" : "failed")
}

export function stepSetup(state: SetupState, event: SetupEvent): SetupState {
  switch (event.kind) {
    case "read":
      return event.ticket > state.latest ? { ...state, latest: event.ticket } : state
    case "told":
      if (event.ticket <= state.newest) return state
      return isSame(state.setup, event.setup)
        ? { ...state, newest: event.ticket }
        : { ...state, newest: event.ticket, setup: event.setup, refused: null }
    case "asked":
      return canStep(state, event.step)
        ? { ...state, doing: event.step, refused: null }
        : state
    case "ended":
      return state.doing === null
        ? state
        : {
            ...state,
            newest: state.latest,
            doing: null,
            refused: event.answer === "done" ? null : event.answer,
          }
    case "looked":
      return state.refused === null ? state : { ...state, refused: null }
  }
}

const isSame = (one: ChatSetup | null, other: ChatSetup | null): boolean =>
  JSON.stringify(one) === JSON.stringify(other)
