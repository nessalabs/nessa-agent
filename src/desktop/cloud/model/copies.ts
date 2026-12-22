import type { ArtifactKind } from "../../workspace/model/artifacts"
import { artifactRefKey, type ArtifactRef } from "./artifact-ref"

export type CopyState =
  "off" | "only_here" | "waiting" | "copied" | "failed" | "not_copyable"

export type CopyingState =
  "off" | "starting" | "copying" | "up_to_date" | "waiting" | "full" | "stopping"

export interface CopyComputer {
  readonly computerId: string
  readonly name: string
  readonly here: boolean
  readonly awake?: boolean
  readonly copies: number
  readonly copiedAt?: number
}

export interface CopiesStanding {
  readonly state: CopyingState
  readonly waiting: number
  readonly copied: number
  readonly onlyHere: number
  readonly failed: number
  readonly copiedAt?: number
  readonly computers: readonly CopyComputer[]
}

export interface CopyKey {
  readonly computerId: string
  readonly artifactId: string
  readonly version: number
}

export interface CopyRow extends CopyKey {
  readonly name: string
  readonly kind: ArtifactKind
  readonly mimeType: string
  readonly size: number
  readonly copiedAt: number
}

export interface CopyRows {
  readonly rows: readonly CopyRow[]
  readonly next?: string
}

export interface OpenedCopy {
  readonly row: CopyRow
  readonly bytes: Uint8Array
}

export type CopyStates = ReadonlyMap<string, CopyState>

export type CopiesChange =
  | { readonly kind: "keep_all"; readonly on: boolean }
  | { readonly kind: "keep_one"; readonly artifact: ArtifactRef; readonly on: boolean }

export type ArtifactPlace = "published" | "synced" | "only_here"

export function placeOfArtifact(
  artifact: ArtifactRef,
  published: ReadonlyMap<string, unknown>,
  copies: CopyStates,
): ArtifactPlace {
  const key = artifactRefKey(artifact)
  if (published.has(key)) return "published"
  return copies.get(key) === "copied" ? "synced" : "only_here"
}

export function asleepComputers(standing: CopiesStanding): readonly CopyComputer[] {
  return standing.computers.filter(
    (each) => !each.here && each.awake === false && each.copies > 0,
  )
}
