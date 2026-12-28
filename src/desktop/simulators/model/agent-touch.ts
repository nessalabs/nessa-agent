import type { Spot } from "./phone-inputs"

export interface AgentUse {
  readonly number: number
  readonly tool: string
  readonly sent: readonly { readonly name: string; readonly value: number }[]
}

export interface AgentTouch {
  readonly from: Spot
  readonly to?: Spot
  readonly milliseconds: number
}

const whole = 10_000
const dragMs = 300
const mostDragMs = 5_000

export const arrowMs = { comes: 160, goes: 420, rests: 6_000 } as const

export function touchOf({ tool, sent }: AgentUse): AgentTouch | undefined {
  const numbers = new Map(sent.map(({ name, value }) => [name, value]))
  const spot = (x: string, y: string): Spot | undefined => {
    const at = { x: numbers.get(x), y: numbers.get(y) }
    return at.x === undefined || at.y === undefined ? undefined : { x: at.x, y: at.y }
  }
  const isOnPhone = (at: Spot | undefined): at is Spot =>
    at !== undefined && [at.x, at.y].every((part) => part >= 0 && part <= whole)
  if (tool === "tap") {
    const from = spot("x", "y")
    return isOnPhone(from) ? { from, milliseconds: 0 } : undefined
  }
  if (tool !== "drag") return undefined
  const from = spot("fromX", "fromY")
  const to = spot("toX", "toY")
  const milliseconds = numbers.get("milliseconds") ?? dragMs
  return isOnPhone(from) && isOnPhone(to)
    ? { from, to, milliseconds: Math.min(mostDragMs, Math.max(1, milliseconds)) }
    : undefined
}

export type Arrow =
  | { readonly is: "away"; readonly seen: number }
  | {
      readonly is: "going" | "dragging" | "resting"
      readonly seen: number
      readonly at: Spot
      readonly touch: AgentTouch
      readonly takesMs: number
    }

export type ArrowStep =
  | { readonly type: "used"; readonly use: AgentUse | undefined }
  | { readonly type: "passed"; readonly by: Arrow }

export const arrowBefore = (use: AgentUse | undefined): Arrow => ({
  is: "away",
  seen: use?.number ?? 0,
})

export function arrowAfter(arrow: Arrow, step: ArrowStep): Arrow {
  if (step.type === "used") {
    const { use } = step
    if (use === undefined || use.number <= arrow.seen) return arrow
    const touch = touchOf(use)
    if (!touch) return { ...arrow, seen: use.number }
    const takesMs = arrow.is === "away" ? arrowMs.comes : arrowMs.goes
    return { is: "going", seen: use.number, at: touch.from, touch, takesMs }
  }
  if (step.by !== arrow) return arrow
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
    case "away":
      return { is: "away", seen: arrow.seen }
  }
}
