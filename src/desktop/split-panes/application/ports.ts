import type { Carried } from "../model/drop"
import type { PaneKey, PaneLayout, Zone } from "../model/pane-layout"
import type { PaneEdge, PaneRoom } from "../model/pane-sizing"

export interface Drop {
  readonly carried: Carried
  readonly target: PaneKey
  readonly zone: Zone
  readonly room: PaneRoom | undefined
}

export interface EdgeMove {
  readonly edge: PaneEdge
  readonly fraction: number
  readonly pair: number
}

export interface SplitPanesSource {
  layout(): PaneLayout | null
  subscribe(onChange: () => void): () => void
  watched(): readonly unknown[]
  holds(item: string): boolean
  targetable(): boolean
  measure(): PaneRoom | undefined
  commitDrop(drop: Drop): void
  resize(move: EdgeMove): void
  equalize(): void
  fit(): void
}
