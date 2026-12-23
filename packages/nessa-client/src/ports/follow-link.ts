import type { Ending, Part } from "../domain/model/follow.js"

export interface FollowHeard<Change, Refusal> {
  part(part: Part<Change>): void
  ended(ending: Ending<Refusal>): void
  unanswered(): void
}

export interface LinkHeard<Refusal> {
  connected(up: boolean): void
  gone(refusal: Refusal): void
}

export interface FollowLink<Change, Refusal> {
  watch(heard: LinkHeard<Refusal>): () => void
  open(open: number, after: string | undefined, heard: FollowHeard<Change, Refusal>): void
  stop(open: number): void
}

export interface FollowTiming {
  after(ms: number, run: () => void): () => void
  chance(): number
}
