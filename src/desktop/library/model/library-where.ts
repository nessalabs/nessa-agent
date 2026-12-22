import { artifactRefKey } from "../../cloud/model/artifact-ref"
import {
  placeOfArtifact,
  type ArtifactPlace,
  type CopyState,
} from "../../cloud/model/copies"
import type { PageLink } from "../../publish/model/page"
import type { LibraryWhere } from "./library-place"
import type { LibraryRow } from "./library-row"

export type Answered<V> = ReadonlyMap<string, V | null>

export interface PlacesKnown {
  readonly pages: Answered<PageLink> | undefined
  readonly copies: Answered<CopyState> | undefined
}

type Owned = Pick<LibraryRow, "gatewayId" | "artifactId" | "reach">

export const whereNames: Readonly<Record<LibraryWhere, string>> = {
  any: "Anywhere",
  published: "Published",
  synced: "Synced",
  only_here: "Only on this computer",
}

export const whereChoices = Object.keys(whereNames) as readonly LibraryWhere[]

export function pageOfRow(row: Owned, known: PlacesKnown): PageLink | undefined {
  return row.reach === "share"
    ? undefined
    : (known.pages?.get(artifactRefKey(row)) ?? undefined)
}

export function copyOfRow(row: Owned, known: PlacesKnown): CopyState | undefined {
  return row.reach === "share"
    ? undefined
    : (known.copies?.get(artifactRefKey(row)) ?? undefined)
}

export function placeOfRow(row: Owned, known: PlacesKnown): ArtifactPlace | undefined {
  if (row.reach === "share") return undefined
  const key = artifactRefKey(row)
  const page = known.pages?.get(key)
  if (page) return "published"
  const copy = known.copies?.get(key)
  if (page === undefined || !copy) return undefined
  return placeOfArtifact(row, new Map(), new Map([[key, copy]]))
}

export function syncingOf(known: PlacesKnown): boolean | undefined {
  const states = [...(known.copies?.values() ?? [])].filter((state) => state !== null)
  return states.length === 0 ? undefined : states.some((state) => state !== "off")
}

export function whereNote(
  row: Owned,
  known: PlacesKnown,
  where: LibraryWhere,
): string | undefined {
  const place = placeOfRow(row, known)
  if (place === undefined || place === where) return undefined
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
  return {
    rows: rows.filter((row) => placeOfRow(row, known) === where),
    unknown: rows.some(
      (row) => row.reach !== "share" && placeOfRow(row, known) === undefined,
    ),
  }
}
