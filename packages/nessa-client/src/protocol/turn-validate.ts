import type { TurnFollowed } from "../generated/product.js"
import { checkedChange } from "./product-shape.js"

export function turnFollowed(change: unknown): TurnFollowed {
  const told = checkedChange("turns.followView", change) as TurnFollowed
  const ended = told.state === "ended"
  const named = told.turnId !== undefined && told.outcome !== undefined
  if (ended !== named || (told.text !== undefined && !ended)) {
    throw new Error("turns.followView contradicts itself")
  }
  return told
}
