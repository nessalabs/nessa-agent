import { useRef } from "react"
import { nearestTurn } from "../model/held"

export function useRoll(turn: number): number {
  const last = useRef(turn)
  last.current = nearestTurn(last.current, turn)
  return last.current
}
