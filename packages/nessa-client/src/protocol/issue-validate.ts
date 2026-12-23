import {
  IssuePriority,
  IssueStatus,
  type Issue,
  type IssueCard,
  type IssueCursor,
  type IssueEntry,
  type IssueEntryAck,
  type IssueListResult,
  type IssueListParams,
  type IssueFollowed,
  type IssueChildrenResult,
  type IssueReadGithubResult,
  type IssueReadResult,
  type IssueReadTextResult,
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
    text(record(helper, `${what} helper`).threadId, `${what} helper thread`),
  )
  if (item.lead !== undefined)
    text(record(item.lead, `${what} lead`).threadId, `${what} lead`)
  whole(item.version, `${what} version`)
  whole(item.changeSeq, `${what} changeSeq`)
}

export function issueCard(value: unknown): IssueCard {
  const item = record(value, "card")
  common(item, "card")
  whole(item.descriptionBytes, "card descriptionBytes")
  return item as unknown as IssueCard
}

export function issue(value: unknown): Issue {
  const item = record(value, "issue")
  common(item, "issue")
  text(item.description, "issue description")
  return item as unknown as Issue
}

function entry(value: unknown): IssueEntry {
  const item = record(value, "entry")
  text(item.entryId, "entry id")
  whole(item.at, "entry time")
  if (item.kind !== "comment" && item.kind !== "event") invalid("entry kind")
  return item as unknown as IssueEntry
}

export function issueAnswer(value: unknown): Issue {
  return issue(record(value, "answer").issue)
}

export function issueRead(value: unknown): IssueReadResult {
  const item = record(value, "read")
  if (typeof item.moreEntries !== "boolean") invalid("moreEntries")
  return {
    issue: issue(item.issue),
    entries: list(item.entries, "entries").map(entry),
    moreEntries: item.moreEntries,
  }
}

export function issueReadText(value: unknown): IssueReadTextResult {
  const item = record(value, "text")
  return { text: text(item.text, "text"), bytes: whole(item.bytes, "bytes") }
}

export function issueEntryAck(value: unknown): IssueEntryAck {
  const item = record(value, "ack")
  return {
    entryId: text(item.entryId, "ack entryId"),
    issueId: text(item.issueId, "ack issueId"),
    at: whole(item.at, "ack at"),
  }
}

export function issueList(value: unknown, request: IssueListParams): IssueListResult {
  const item = record(value, "list")
  const board = item.providerBoard as IssueListResult["providerBoard"]
  if (board) whole(board.sourceVersion, "source version")
  if (board?.sourceVersion !== request.providerSourceVersion)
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
    issues: list(item.issues, "list issues").map(issueCard),
    head: issueCursor(item.head, "list head"),
    more: item.more,
    ...(item.before === undefined
      ? {}
      : { before: issueCursor(item.before, "list before") }),
    ...(item.restarted === true ? { restarted: true as const } : {}),
  }
}

export function issueChildren(value: unknown): IssueChildrenResult {
  const item = record(value, "children")
  if (typeof item.complete !== "boolean") invalid("children complete")
  const issues = list(item.issues, "children").map(issueCard)
  if (item.cursor === undefined) {
    if (!item.complete) invalid("children cursor")
    return { issues, complete: item.complete }
  }
  const cursor = {
    number: whole(record(item.cursor, "children cursor").number, "children cursor"),
  }
  return { issues, complete: item.complete, cursor }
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

export function issueFollowed(value: unknown): IssueFollowed {
  const change = checkedChange("issue.follow", value) as IssueFollowed
  if (Object.keys(change).length !== 1) invalid("change")
  if (change.source) checkIssueSource(change.source)
  return change
}

const pullStates = new Set(["open", "draft", "merged", "closed"])
const rolls = new Set(["merged", "failed", "passed", "running", "noChecks"])
const reviews = new Set(["none", "commented", "approved", "changesRequested", "unknown"])
const checkStates = new Set(["passed", "failed", "running", "queued", "skipped"])

function oneOf(value: unknown, known: ReadonlySet<string>, what: string): void {
  if (typeof value !== "string" || !known.has(value)) invalid(what)
}

export function issueReadGithub(value: unknown): IssueReadGithubResult {
  const item = record(value, "github read")
  text(item.issueId, "github issue")
  whole(item.readAt, "github read time")
  if (typeof item.fresh !== "boolean") invalid("github fresh")
  if (item.retryAt !== undefined) whole(item.retryAt, "github retry time")
  if (typeof item.truncated !== "boolean") invalid("github truncated")
  for (const pull of list(item.pullRequests, "github pull requests")) {
    const one = record(pull, "github pull request")
    text(one.reference, "pull reference")
    if (typeof one.title !== "string") invalid("pull title")
    oneOf(one.state, pullStates, "pull state")
    oneOf(one.roll, rolls, "pull roll")
    oneOf(one.review, reviews, "pull review")
    whole(one.commits, "pull commits")
    if (typeof one.base !== "string") invalid("pull base")
    if (one.mergedBy !== undefined) text(one.mergedBy, "pull merged by")
    if (one.conflicts !== undefined && typeof one.conflicts !== "boolean")
      invalid("pull conflicts")
    for (const reviewer of list(one.reviewers, "pull reviewers"))
      text(reviewer, "reviewer")
    if (typeof one.checksTruncated !== "boolean") invalid("pull checks truncated")
    if (typeof one.checking !== "boolean") invalid("pull checking")
    for (const check of list(one.checks, "pull checks")) {
      const run = record(check, "pull check")
      text(run.name, "check name")
      oneOf(run.state, checkStates, "check state")
      if (run.seconds !== undefined) whole(run.seconds, "check seconds")
    }
  }
  for (const linked of list(item.issues, "github issues")) {
    const one = record(linked, "github issue")
    text(one.reference, "github issue reference")
    if (typeof one.title !== "string") invalid("github issue title")
    if (typeof one.closed !== "boolean") invalid("github issue closed")
  }
  return value as IssueReadGithubResult
}
