import { artifactRefKey } from "../../cloud/model/artifact-ref"
import {
  placeOfArtifact,
  type ArtifactPlace,
  type CopyingState,
  type CopyState,
} from "../../cloud/model/copies"
import type { PageLink } from "../../publish/model/page"
import type { LibraryWhere } from "./library-place"
import type { LibraryRow } from "./library-row"

export type Answered<V> = ReadonlyMap<string, V | null>

export type Part<V> = Answered<V> | "absent" | undefined

export interface PlacesKnown {
  readonly pages: Part<PageLink>
  readonly copies: Part<CopyState>
}

type Owned = Pick<LibraryRow, "gatewayId" | "artifactId" | "reach">

export const whereNames: Readonly<Record<LibraryWhere, string>> = {
  any: "Anywhere",
  published: "Published",
  synced: "Synced",
  only_here: "Only on this computer",
}

export function whereChoices(
  known: PlacesKnown,
  now: LibraryWhere,
): readonly LibraryWhere[] {
  const offered: readonly LibraryWhere[] = [
    "any",
    ...(known.pages === "absent" ? [] : (["published"] as const)),
    ...(known.copies === "absent" ? [] : (["synced", "only_here"] as const)),
  ]
  return offered.includes(now) ? offered : [...offered, now]
}

function answerFor<V>(row: Owned, part: Part<V>): V | null | undefined {
  if (row.reach === "share" || part === "absent") return null
  return part?.get(artifactRefKey(row))
}

export function pageOfRow(row: Owned, known: PlacesKnown): PageLink | undefined {
  return answerFor(row, known.pages) ?? undefined
}

export function copyOfRow(row: Owned, known: PlacesKnown): CopyState | undefined {
  return answerFor(row, known.copies) ?? undefined
}

export function placeOfRow(
  row: Owned,
  known: PlacesKnown,
): ArtifactPlace | null | undefined {
  const page = answerFor(row, known.pages)
  if (page) return "published"
  const copy = answerFor(row, known.copies)
  if (copy === null) return null
  if (page === undefined || copy === undefined) return undefined
  return placeOfArtifact(row, new Map(), new Map([[artifactRefKey(row), copy]]))
}

function isAt(row: Owned, known: PlacesKnown, where: ArtifactPlace): boolean | undefined {
  if (where === "published") {
    const page = answerFor(row, known.pages)
    return page === undefined ? undefined : page !== null
  }
  const place = placeOfRow(row, known)
  return place === undefined ? undefined : place === where
}

export function syncingOn(state: CopyingState): boolean {
  return state !== "off" && state !== "stopping"
}

export function whereNote(
  row: Owned,
  known: PlacesKnown,
  where: LibraryWhere,
): string | undefined {
  const place = placeOfRow(row, known)
  if (!place || place === where) return undefined
  if (place === "published") return "Published"
  return place === "only_here" && copyOfRow(row, known) !== "off"
    ? "Only here"
    : undefined
}

export interface WhereRows<R> {
  readonly rows: readonly R[]
  readonly unknown: boolean
}

export function rowsWhere<R extends Owned>(
  rows: readonly R[],
  known: PlacesKnown,
  where: LibraryWhere,
): WhereRows<R> {
  if (where === "any") return { rows, unknown: false }
  const at = rows.map((row) => isAt(row, known, where))
  return {
    rows: rows.filter((_, index) => at[index]),
    unknown: at.includes(undefined),
  }
}
