import type { HeldChange } from "../../cloud/model/held"
import type { PageClash } from "./clash"
import { keepsUp, type PageDraft, type PublishedPage } from "./page"
import type { BuildingChange, OverPageChange, PageChange } from "./page-change"
import type { PagePerson } from "./people"

export interface Building {
  readonly page: PublishedPage
  readonly clash: PageClash | null
}

export type ClashStep =
  | { readonly kind: "settled" }
  | { readonly kind: "merging"; readonly clash: PageClash }
  | {
      readonly kind: "behind" | "failed"
      readonly clash: PageClash
      readonly merge: BuildingChange
    }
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
  const { merge, change: overClash } = clash
  switch (merge.kind) {
    case "merging":
      return { kind: "merging", clash }
    case "not_started":
    case "failed":
      return {
        kind: merge.kind === "failed" ? "failed" : "behind",
        clash,
        merge: { kind: "merge", pageId: page.pageId, overClash, access: page.access },
      }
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

export interface MergeWatch {
  readonly last: Building & { readonly clash: PageClash }
  readonly isRunning: boolean
  readonly press?: MergePress
}

interface MergePress {
  readonly id: string
  readonly wasRunning: boolean
}

export interface WatchedRead extends Building {
  readonly press: HeldChange<PageChange>
}

function mergeAsked(press: HeldChange<PageChange>): string | undefined {
  const isOpen = press.kind === "sending" || press.kind === "confirming"
  return isOpen && press.change.kind === "merge" ? press.id : undefined
}

export function watchMerge(
  watch: MergeWatch | null,
  { page, clash, press }: WatchedRead,
): MergeWatch | null {
  if (watch?.press && press.kind === "refused" && press.id === watch.press.id) {
    const { press: refused, ...rest } = watch
    return { ...rest, isRunning: refused.wasRunning }
  }
  if (clash === null) return watch
  const id = mergeAsked(press)
  const isNewPress = id !== undefined && id !== watch?.press?.id
  const isSameRead = watch?.last.page === page && watch.last.clash === clash
  if (isSameRead && !isNewPress) return watch
  const wasRunning = clash.merge.kind === "merging" || (isSameRead && watch.isRunning)
  return {
    last: { page, clash },
    isRunning: id !== undefined || wasRunning,
    ...(id === undefined ? {} : { press: { id, wasRunning } }),
  }
}

export function stepAfter(watch: MergeWatch | null, building: Building): ClashStep {
  const { page, clash } = building
  const isWatched =
    clash === null &&
    watch !== null &&
    watch.last.page.pageId === page.pageId &&
    page.state === "live"
  if (!isWatched) return clashStep(building)
  const { last, isRunning } = watch
  const { ready } = page
  return isRunning && ready && ready.version > (last.page.ready?.version ?? 0)
    ? clashStep({
        page,
        clash: { ...last.clash, merge: { kind: "merged", version: ready.version } },
      })
    : { kind: "settled" }
}

export type UpdateStep =
  | { readonly kind: "none" }
  | { readonly kind: "merge"; readonly clash: PageClash }
  | {
      readonly kind: "ready"
      readonly version: number
      readonly what?: string
      readonly publish: OverPageChange
    }

export function updateStep(building: Building): UpdateStep {
  const { ready, pageId, change: over } = building.page
  const step = clashStep(building)
  switch (step.kind) {
    case "behind":
    case "merging":
    case "failed":
      return { kind: "merge", clash: step.clash }
    case "merged": {
      const { version, publish } = step
      const what = ready?.version === version ? ready.what : undefined
      return { kind: "ready", version, publish, ...(what === undefined ? {} : { what }) }
    }
    case "settled": {
      if (!ready || keepsUp(building.page)) return { kind: "none" }
      const { version, what } = ready
      return {
        kind: "ready",
        version,
        publish: { kind: "update", pageId, version, over },
        ...(what === undefined ? {} : { what }),
      }
    }
  }
}

export function draftStep({ draft, pageId, change: over }: PublishedPage): DraftStep {
  if (!draft) return { kind: "none" }
  if (!draft.hasLive) return { kind: "old", draft }
  const { releaseId } = draft
  return {
    kind: "open",
    draft,
    publish: { kind: "make_live", pageId, releaseId, over, fromDraft: true },
  }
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

export function isSamePress(one: unknown, other: unknown): boolean {
  return JSON.stringify(one) === JSON.stringify(other)
}

export function buildingAwaits(building: Building, change: PageChange): boolean {
  const { page } = building
  switch (change.kind) {
    case "update": {
      const step = updateStep(building)
      return step.kind === "ready" && isSamePress(step.publish, change)
    }
    case "make_live": {
      const step = draftStep(page)
      return page.draft?.releaseId === change.releaseId
        ? step.kind === "open" && isSamePress(step.publish, change)
        : page.change <= change.over
    }
    case "publish_draft":
      return isSamePress(nextDraft(page), change)
    case "close_draft":
      return page.draft?.releaseId === change.releaseId
    case "merge": {
      const step = clashStep(building)
      return "merge" in step && isSamePress(step.merge, change)
    }
    default:
      return true
  }
}

export function isBuilding({ kind }: PageChange): boolean {
  switch (kind) {
    case "update":
    case "make_live":
    case "publish_draft":
    case "close_draft":
    case "merge":
      return true
    default:
      return false
  }
}

export function isAboutPeople({ kind }: PageChange): boolean {
  return kind === "invite" || kind === "set_role" || kind === "remove_person"
}

export function hasInvited(
  people: readonly PagePerson[],
  invite: Extract<PageChange, { kind: "invite" }>,
): boolean {
  return people.some(
    ({ email, role }) =>
      role === invite.role && email?.toLowerCase() === invite.email.toLowerCase(),
  )
}

export function peopleAwait(people: readonly PagePerson[], change: PageChange): boolean {
  switch (change.kind) {
    case "invite":
      return !hasInvited(people, change)
    case "remove_person":
      return people.some(
        ({ personId, revision: at }) =>
          personId === change.personId && at === change.overPerson,
      )
    default:
      return true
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
  const { artifact, liveVersion, releaseId, hasLive } = page
  if (!artifact) return true
  return (
    clash === null && releaseId !== undefined && liveVersion === undefined && !hasLive
  )
}
