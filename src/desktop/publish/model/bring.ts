import type { ArtifactRef } from "../../cloud/model/artifact-ref"
import type { PageAccess } from "./page"

export interface CopyPlace {
  readonly folderId?: string
  readonly channelId?: string
}

export function isSamePlace(one: CopyPlace, other: CopyPlace | undefined): boolean {
  return one.folderId === other?.folderId && one.channelId === other?.channelId
}

export interface CopyChoice {
  readonly id: string
  readonly label: string
  readonly section?: string
  readonly place: CopyPlace
}

export type BringFrom =
  | { readonly kind: "copy"; readonly url: string; readonly place: CopyPlace }
  | { readonly kind: "live"; readonly pageId: string; readonly access: PageAccess }

export interface Brought {
  readonly artifact: ArtifactRef
  readonly version: number
}

export function copyFrom(link: string, place: CopyPlace = {}): BringFrom | undefined {
  const typed = link.trim()
  if (!URL.canParse(typed)) return undefined
  const { protocol, origin, pathname } = new URL(typed)
  if (protocol !== "https:") return undefined
  return { kind: "copy", url: `${origin}${pathname.replace(/\/+$/, "")}`, place }
}
