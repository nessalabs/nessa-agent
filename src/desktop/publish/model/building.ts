import type { PageClash } from "./clash"
import type { PageDraft, PublishedPage } from "./page"
import type { BuildingChange, OverPageChange } from "./page-change"
import type { PagePerson } from "./people"

export interface Building {
  readonly page: PublishedPage
  readonly clash: PageClash | null
}

export type ClashStep =
  | { readonly kind: "settled" }
  | { readonly kind: "behind" | "merging" | "failed"; readonly clash: PageClash }
  | {
      readonly kind: "merged"
      readonly clash: PageClash
      readonly version: number
      readonly publish: OverPageChange
    }

export type DraftStep =
  | { readonly kind: "none" }
  | { readonly kind: "old"; readonly draft: PageDraft }
  | {
      readonly kind: "open"
      readonly draft: PageDraft
      readonly publish: OverPageChange
    }

export function clashStep({ page, clash }: Building): ClashStep {
  if (clash === null) return { kind: "settled" }
  const { merge } = clash
  switch (merge.kind) {
    case "not_started":
      return { kind: "behind", clash }
    case "merging":
    case "failed":
      return { kind: merge.kind, clash }
    case "merged": {
      const version = Math.max(merge.version, page.ready?.version ?? 0)
      const { pageId, change: over } = page
      return {
        kind: "merged",
        clash,
        version,
        publish: { kind: "update", pageId, version, over },
      }
    }
  }
}

export function draftStep({ draft, pageId, change: over }: PublishedPage): DraftStep {
  if (!draft) return { kind: "none" }
  if (!draft.hasLive) return { kind: "old", draft }
  const { releaseId } = draft
  return { kind: "open", draft, publish: { kind: "make_live", pageId, releaseId, over } }
}

export function nextDraft({
  artifact,
  ready,
  draft,
  pageId,
}: PublishedPage): Extract<BuildingChange, { kind: "publish_draft" }> | undefined {
  if (!artifact || !ready || ready.version === draft?.version) return undefined
  return {
    kind: "publish_draft",
    pageId,
    artifact,
    version: ready.version,
    ...(draft ? { replaces: draft.releaseId } : {}),
  }
}

export function buildersOf(people: readonly PagePerson[]): readonly PagePerson[] {
  return people.filter(({ role }) => role === "owner" || role === "build")
}

export function mayInvite({ yourRole }: PublishedPage): boolean {
  return yourRole === "owner"
}

export function mayBuild({ yourRole }: PublishedPage): boolean {
  return yourRole === "owner" || yourRole === "build"
}

export function isMissingHere({ page, clash }: Building): boolean {
  const { artifact, liveVersion, releaseId } = page
  return (
    !artifact || (clash === null && releaseId !== undefined && liveVersion === undefined)
  )
}
