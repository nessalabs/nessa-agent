import { artifactRefKey } from "../../cloud/model/artifact-ref"
import {
  placeOfArtifact,
  type ArtifactPlace,
  type CopyState,
  type CopyStates,
} from "../../cloud/model/copies"
import type { PublishedPage } from "../../publish/model/page"
import type { LibraryWhere } from "./library-place"
import type { LibraryRow } from "./library-row"

export type LivePages = ReadonlyMap<string, PublishedPage>

export interface PlacesKnown {
  readonly pages: LivePages | undefined
  readonly copies: CopyStates | undefined
}

type Owned = Pick<LibraryRow, "gatewayId" | "artifactId" | "reach">

export const whereNames: Readonly<Record<LibraryWhere, string>> = {
  any: "Anywhere",
  published: "Published",
  synced: "Synced",
  only_here: "Only on this computer",
}

export const whereChoices = Object.keys(whereNames) as readonly LibraryWhere[]

export function livePages(pages: readonly PublishedPage[]): LivePages {
  return new Map(
    pages.flatMap((page) =>
      page.state === "live" && page.artifact
        ? [[artifactRefKey(page.artifact), page] as const]
        : [],
    ),
  )
}

export function pageOfRow(row: Owned, known: PlacesKnown): PublishedPage | undefined {
  return row.reach === "share" ? undefined : known.pages?.get(artifactRefKey(row))
}

export function copyOfRow(row: Owned, known: PlacesKnown): CopyState | undefined {
  return row.reach === "share" ? undefined : known.copies?.get(artifactRefKey(row))
}

export function placeOfRow(row: Owned, known: PlacesKnown): ArtifactPlace | undefined {
  if (pageOfRow(row, known)) return "published"
  const { pages, copies } = known
  if (pages === undefined || copies === undefined || copyOfRow(row, known) === undefined)
    return undefined
  return placeOfArtifact(row, new Set(), copies)
}

export function syncingOf(known: PlacesKnown): boolean | undefined {
  if (known.copies === undefined || known.copies.size === 0) return undefined
  return [...known.copies.values()].some((state) => state !== "off")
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
