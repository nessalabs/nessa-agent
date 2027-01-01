import type {
  DefinitionChanged,
  DefinitionFileChange,
  DefinitionInvalidDetails,
  DefinitionTurn,
  DefinitionVersion,
  DefinitionsGetResult,
} from "@nessa/client/internal"
import type { DefinitionKind, DefinitionLook, DefinitionRuns } from "../model/definition"
import type { DefinitionNumbers } from "../model/compare"
import type { Ref, Saved } from "../model/definition"
import type { Refusal } from "../model/refusal-words"
import type { Addable, OnComputer } from "../model/found"

export type Changed =
  | { readonly ok: true; readonly now: DefinitionChanged }
  | {
      readonly ok: false
      readonly why: Refusal
      readonly problem?: DefinitionInvalidDetails
    }

export interface Page<T> {
  readonly items: readonly T[]
  readonly more: boolean
}

export interface ToSave {
  readonly files: readonly DefinitionFileChange[]
  readonly note: string
  readonly ifLatest: number
  readonly baseVersion?: number
  readonly description?: string
  readonly runs?: DefinitionRuns
}

export type SavedBy = "draft" | "runs"

export interface DefinitionsGateway {
  list(kind: DefinitionKind): Promise<readonly Saved[]>
  get(ref: Ref, version: number): Promise<DefinitionsGetResult>
  text(ref: Ref, version: number, path: string): Promise<string>
  versions(ref: Ref, before?: number): Promise<Page<DefinitionVersion>>
  numbers(ref: Ref): Promise<readonly DefinitionNumbers[]>
  turns(ref: Ref, before?: number): Promise<Page<DefinitionTurn>>
  found(): Promise<OnComputer>
  save(ref: Ref, what: ToSave, by: SavedBy): Promise<Changed>
  use(ref: Ref, version: number, ifInUse: number): Promise<Changed>
  putAway(ref: Ref, away: boolean): Promise<Changed>
  draw(ref: Ref, look: DefinitionLook): Promise<Changed>
  add(item: Addable, note: string): Promise<Changed>
}
