import type { ArtifactRef } from "../../cloud/model/artifact-ref"

export type BringFrom =
  | { readonly kind: "copy"; readonly url: string }
  | { readonly kind: "live"; readonly pageId: string }

export interface Brought {
  readonly artifact: ArtifactRef
  readonly version: number
}

export function copyFrom(link: string): BringFrom | undefined {
  const typed = link.trim()
  if (!URL.canParse(typed)) return undefined
  const { protocol, origin, pathname } = new URL(typed)
  if (protocol !== "https:") return undefined
  return { kind: "copy", url: `${origin}${pathname.replace(/\/+$/, "")}` }
}
