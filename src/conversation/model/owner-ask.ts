export interface OwnerAskChoiceView {
  label: string
  consequence: string
  undo?: "easy" | "costly" | "no"
  effort?: "small" | "medium" | "large"
  pros?: string[]
  cons?: string[]
  detail?: string
  picks?: "folder"
}

export interface OwnerAskView {
  askId: string
  question: string
  choices: OwnerAskChoiceView[]
  recommended: number
  reason: string
  summary?: string
  autoPick?: "allowed" | "never"
  access?: OwnerAskAccessView
  shownAtMs?: number
  screeningDeadlineMs?: number
}

export const screeningLabel = "Screening…"

export function isScreeningAsk(
  ask: Pick<OwnerAskShown, "screeningDeadlineMs" | "shownAtMs">,
): boolean {
  return ask.screeningDeadlineMs !== undefined && ask.shownAtMs === undefined
}

export interface OwnerAskAccessView {
  mode: "auto" | "full"
  grants: string[]
}

export type OwnerAskChoiceShown = Readonly<Omit<OwnerAskChoiceView, "pros" | "cons">> & {
  readonly pros?: readonly string[]
  readonly cons?: readonly string[]
}

export type OwnerAskShown = Readonly<Omit<OwnerAskView, "choices">> & {
  readonly choices: readonly OwnerAskChoiceShown[]
}

export const undoLabels = {
  easy: "Easy to undo",
  costly: "Costly to undo",
  no: "Can't undo",
} as const satisfies Record<NonNullable<OwnerAskChoiceView["undo"]>, string>

export function undoDiffers(ask: Pick<OwnerAskShown, "choices">): boolean {
  const undos = ask.choices.map((choice) => choice.undo)
  return undos.every((undo) => undo !== undefined) && new Set(undos).size > 1
}
