import {
  IssuePriority,
  IssueStatus,
  type IssueCard,
  type IssueCursor,
  type IssuesListResult,
  type IssuesListParams,
  type IssuesFollowed,
  type IssuesListChildrenResult,
} from "../generated/product.js"
import { checkedChange, fitsProductShape } from "./product-shape.js"

function invalid(what: string): never {
  throw new TypeError(`issue answer has invalid ${what}`)
}

function record(value: unknown, what: string): Record<string, unknown> {
  if (typeof value !== "object" || value === null || Array.isArray(value)) invalid(what)
  return value as Record<string, unknown>
}

function list(value: unknown, what: string): unknown[] {
  if (!Array.isArray(value)) invalid(what)
  return value
}

function text(value: unknown, what: string): string {
  if (typeof value !== "string") invalid(what)
  return value
}

function whole(value: unknown, what: string): number {
  if (!Number.isSafeInteger(value) || (value as number) < 0) invalid(what)
  return value as number
}

const statuses = new Set<string>(Object.values(IssueStatus))
const priorities = new Set<string>(Object.values(IssuePriority))

export function issueCursor(value: unknown, what = "cursor"): IssueCursor {
  const item = record(value, what)
  const incarnation = text(item.incarnation, `${what} incarnation`)
  if (incarnation.length === 0 || incarnation.length > 64) invalid(`${what} incarnation`)
  return { incarnation, changeSeq: whole(item.changeSeq, `${what} changeSeq`) }
}

function common(item: Record<string, unknown>, what: string): void {
  text(item.issueId, `${what} issueId`)
  whole(item.number, `${what} number`)
  text(item.projectId, `${what} projectId`)
  text(item.title, `${what} title`)
  if (!statuses.has(item.status as string)) invalid(`${what} status`)
  if (!priorities.has(item.priority as string)) invalid(`${what} priority`)
  list(item.labels, `${what} labels`).forEach((label) => text(label, `${what} label`))
  list(item.external, `${what} external`)
  list(item.helpers, `${what} helpers`).forEach((helper) =>
    text(record(helper, `${what} helper`).sessionId, `${what} helper thread`),
  )
  if (item.lead !== undefined)
    text(record(item.lead, `${what} lead`).sessionId, `${what} lead`)
  whole(item.version, `${what} version`)
  whole(item.changeSeq, `${what} changeSeq`)
}

export function issueCard(value: unknown): IssueCard {
  const item = record(value, "card")
  common(item, "card")
  whole(item.descriptionBytes, "card descriptionBytes")
  return item as unknown as IssueCard
}

export function issueList(value: unknown, request: IssuesListParams): IssuesListResult {
  const item = record(value, "list")
  const board = item.providerBoard as IssuesListResult["providerBoard"]
  if (board) whole(board.sourceRevision, "source version")
  if (board?.sourceRevision !== request.ifSourceRevision)
    invalid("provider source version")
  const requested = request.providerReviewsFor
  let found = false
  for (const card of board?.issues ?? []) {
    if (card.reviews === undefined) continue
    if (found || card.issueId !== requested || !card.reviews.length)
      invalid("linked reviews")
    for (const review of card.reviews) {
      whole(review.revisionCount, "revision count")
      if (
        review.revisions !== undefined &&
        (!review.snapshotId || review.revisions.length !== review.revisionCount)
      )
        invalid("review snapshot")
    }
    found = true
  }
  if (requested !== undefined && !found) invalid("missing review answer")
  const discussed = (board?.issues ?? []).filter((card) => card.discussion !== undefined)
  if (discussed.some((card) => card.issueId !== request.providerDiscussionFor))
    invalid("issue discussion")
  if (request.providerDiscussionFor !== undefined && discussed.length !== 1)
    invalid("missing discussion answer")
  if (typeof item.more !== "boolean") invalid("list more")
  return {
    ...(board ? { providerBoard: board } : {}),
    items: list(item.issues, "list issues").map(issueCard),
    head: issueCursor(item.head, "list head"),
    more: item.more,
    ...(item.before === undefined
      ? {}
      : { next: issueCursor(item.before, "list before") }),
    ...(item.restarted === true ? { restarted: true as const } : {}),
  }
}

export function issueChildren({
  complete,
  next: cursor,
}: IssuesListChildrenResult): void {
  if (!complete && !cursor) invalid("children cursor")
}

const syncStates = new Set(["off", "idle", "syncing"])

export function checkIssueSource(value: unknown): void {
  const item = record(value, "source answer")
  text(item.projectId, "source project")
  const source = record(item.source, "source")
  if (source.kind !== "nessa" && source.kind !== "github" && source.kind !== "provider")
    invalid("source kind")
  if (source.state !== "pending" && source.state !== "armed") invalid("source state")
  if (source.repository !== undefined) text(source.repository, "source repository")
  if (source.repositoryId !== undefined)
    whole(source.repositoryId, "source repository id")
  const sync = record(item.sync, "source sync")
  if (typeof sync.state !== "string" || !syncStates.has(sync.state)) invalid("sync state")
  whole(sync.sourceVersion, "sync source version")
  if (
    source.kind === "provider" &&
    (source.state !== "armed" ||
      sync.state !== "off" ||
      sync.sourceVersion === 0 ||
      !fitsProductShape(source, "IssueSourceView") ||
      source.repository !== undefined ||
      source.repositoryId !== undefined)
  )
    invalid("provider source")
}

export function issueFollowed(value: unknown): IssuesFollowed {
  const change = checkedChange("issues.follow", value) as IssuesFollowed
  const { issue, source, sourceUnreadable, counts, github } = change
  const told = [issue, source, sourceUnreadable, counts, github]
  if (told.filter((one) => one !== undefined).length !== 1) invalid("change")
  if (source) checkIssueSource(source)
  return change
}
