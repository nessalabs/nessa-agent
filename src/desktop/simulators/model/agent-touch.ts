import type { InputLimits, Spot } from "./phone-inputs"
import { whole } from "./touch"

export interface AgentUse {
  readonly number: number
  readonly tool: string
  readonly sent: readonly UseNumber[]
  readonly answered?: readonly UseNumber[]
}

interface UseNumber {
  readonly name: string
  readonly value: number
}

export interface AgentTouch {
  readonly from: Spot
  readonly to?: Spot
  readonly milliseconds: number
}

const usualDragMs = 300

export const arrowMs = { comes: 160, goes: 420, rests: 6_000, leaves: 160 } as const

export function touchOf(
  { tool, sent, answered = [] }: AgentUse,
  { dragMs }: Pick<InputLimits, "dragMs">,
): AgentTouch | undefined {
  const numbers = new Map(
    (tool === "tap-item" ? answered : sent).map(({ name, value }) => [name, value]),
  )
  const spot = (x: string, y: string): Spot | undefined => {
    const at = { x: numbers.get(x), y: numbers.get(y) }
    return at.x === undefined || at.y === undefined ? undefined : { x: at.x, y: at.y }
  }
  const isOnPhone = (at: Spot | undefined): at is Spot =>
    at !== undefined && [at.x, at.y].every((part) => part >= 0 && part <= whole)
  if (tool === "tap" || tool === "tap-item") {
    const from = spot("x", "y")
    return isOnPhone(from) ? { from, milliseconds: 0 } : undefined
  }
  if (tool !== "drag") return undefined
  const from = spot("fromX", "fromY")
  const to = spot("toX", "toY")
  const milliseconds = numbers.get("milliseconds") ?? usualDragMs
  return isOnPhone(from) && isOnPhone(to)
    ? { from, to, milliseconds: Math.min(dragMs, Math.max(1, milliseconds)) }
    : undefined
}

export type Arrow =
  | { readonly is: "away"; readonly seen: number }
  | {
      readonly is: "going" | "dragging" | "resting" | "leaving"
      readonly seen: number
      readonly at: Spot
      readonly touch: AgentTouch
      readonly takesMs: number
    }

export type ArrowStep =
  | {
      readonly type: "used"
      readonly use: AgentUse | undefined
      readonly limits: Pick<InputLimits, "dragMs">
    }
  | { readonly type: "passed"; readonly by: Arrow }

export const arrowBefore = (use: AgentUse | undefined): Arrow => ({
  is: "away",
  seen: use?.number ?? 0,
})

export function arrowAfter(arrow: Arrow, step: ArrowStep): Arrow {
  if (step.type === "used") {
    const { use } = step
    if (use === undefined || use.number <= arrow.seen) return arrow
    const touch = touchOf(use, step.limits)
    if (!touch) return arrow
    const takesMs = arrow.is === "away" ? arrowMs.comes : arrowMs.goes
    const { number } = use
    return { is: "going", seen: number, at: touch.from, touch, takesMs }
  }
  const isLate =
    arrow.is === "away" || step.by.is !== arrow.is || step.by.seen !== arrow.seen
  if (isLate) return arrow
  switch (arrow.is) {
    case "going":
      return arrow.touch.to
        ? {
            ...arrow,
            is: "dragging",
            at: arrow.touch.to,
            takesMs: arrow.touch.milliseconds,
          }
        : { ...arrow, is: "resting", takesMs: arrowMs.rests }
    case "dragging":
      return { ...arrow, is: "resting", takesMs: arrowMs.rests }
    case "resting":
      return { ...arrow, is: "leaving", takesMs: arrowMs.leaves }
    case "leaving":
      return { is: "away", seen: arrow.seen }
  }
}
