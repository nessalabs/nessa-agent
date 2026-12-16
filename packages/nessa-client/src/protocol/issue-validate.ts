import {
  IssuePriority,
  maxIssueCountsProjects,
  IssueStatus,
  type Issue,
  type IssueCard,
  type IssueChanged,
  type IssueCursor,
  type IssueEntry,
  type IssueEntryAck,
  type IssueGithubChanged,
  type IssueListResult,
  type IssueListParams,
  type IssuePageResult,
  type IssueReadGithubResult,
  type IssueReadResult,
  type IssueReadTextResult,
  type IssueSourceChanged,
  type IssueCounts,
  type IssueSubscribeResult,
} from "../generated/product.js"
import { fitsProductShape } from "./product-shape.js"
import { validSubscriptionId } from "./subscription-validate.js"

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
  const opened = request.providerDiscussionFor
  let discussed = false
  for (const card of board?.issues ?? []) {
    if (card.discussion === undefined) continue
    if (discussed || card.issueId !== opened) invalid("issue discussion")
    if (
      typeof card.discussion.body !== "string" ||
      !Array.isArray(card.discussion.comments)
    )
      invalid("issue discussion")
    discussed = true
  }
  if (opened !== undefined && !discussed) invalid("missing discussion answer")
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

export function issueSubscribeResult(value: unknown): IssueSubscribeResult {
  const item = record(value, "subscribe")
  if (!validSubscriptionId(item.subscriptionId)) invalid("subscriptionId")
  if (typeof item.resumed !== "boolean") invalid("resumed")
  return {
    subscriptionId: item.subscriptionId,
    head: issueCursor(item.head, "head"),
    resumed: item.resumed,
  }
}

export function issuePage(value: unknown): IssuePageResult {
  const item = record(value, "page")
  if (typeof item.complete !== "boolean") invalid("page complete")
  const issues = list(item.issues, "page issues").map(issueCard)
  if (item.cursor === undefined) {
    if (!item.complete) invalid("page cursor")
    return { issues, complete: item.complete }
  }
  const cursor = {
    number: whole(record(item.cursor, "page cursor").number, "page cursor"),
  }
  return { issues, complete: item.complete, cursor }
}

export function issueChangedFrame(value: unknown): Omit<IssueChanged, "subscriptionId"> {
  const item = record(value, "frame")
  const after = issueCursor(item.after, "frame after")
  const cursor = issueCursor(item.cursor, "frame cursor")
  if (after.incarnation !== cursor.incarnation) invalid("frame incarnation")
  const issues = list(item.issues, "frame issues").map(issueCard)
  if (issues.length === 0 || issues.length > 64) invalid("frame size")
  let last = after.changeSeq
  for (const card of issues) {
    if (card.changeSeq <= last) invalid("frame order")
    last = card.changeSeq
  }
  if (last !== cursor.changeSeq) invalid("frame cursor")
  return { after, cursor, issues }
}

export function issueCountsFrame(value: unknown): Omit<IssueCounts, "subscriptionId"> {
  const item = record(value, "counts frame")
  const projects = list(item.projects, "counts projects").map((each) => {
    const count = record(each, "project count")
    return {
      projectId: text(count.projectId, "count project"),
      open: whole(count.open, "open count"),
    }
  })
  if (projects.length > maxIssueCountsProjects) invalid("counts size")
  if (new Set(projects.map((each) => each.projectId)).size !== projects.length)
    invalid("counts project repeated")
  return { projects }
}

const syncStates = new Set(["off", "idle", "syncing"])

export function issueSourceChangedFrame(
  value: unknown,
): Omit<IssueSourceChanged, "subscriptionId"> {
  const item = record(value, "source frame")
  const projectId = text(item.projectId, "source project")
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
  return {
    projectId,
    source: source as unknown as IssueSourceChanged["source"],
    sync: sync as unknown as IssueSourceChanged["sync"],
  }
}

export function issueGithubChangedFrame(
  value: unknown,
): Omit<IssueGithubChanged, "subscriptionId"> {
  const item = record(value, "github frame")
  return { issueId: text(item.issueId, "github issue") }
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
