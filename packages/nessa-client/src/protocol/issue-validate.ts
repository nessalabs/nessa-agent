/**
 * Answers and frames of the `issue.*` methods, held to the shapes the client
 * relies on before anyone believes them. The issue store decides what an
 * issue is; this checks only that an answer is one the schema describes, and
 * that a feed frame is ordered the way the window's copy needs (its change
 * numbers rise, its cursor is the highest of them, and it stays within one
 * incarnation).
 */
import {
  IssuePriority,
  IssueStatus,
  type Issue,
  type IssueCard,
  type IssueChanged,
  type IssueCursor,
  type IssueEntry,
  type IssueEntryAck,
  type IssueListResult,
  type IssuePageResult,
  type IssueReadResult,
  type IssueReadTextResult,
  type IssueSourceChanged,
  type IssueSubscribeResult,
} from "../generated/product.js"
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

/** Checks a cursor over change numbers. */
export function issueCursor(value: unknown, what = "cursor"): IssueCursor {
  const item = record(value, what)
  const incarnation = text(item.incarnation, `${what} incarnation`)
  if (incarnation.length === 0 || incarnation.length > 64) invalid(`${what} incarnation`)
  return { incarnation, changeSeq: whole(item.changeSeq, `${what} changeSeq`) }
}

/** The fields a card and a whole issue share. */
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

/** An answer that is `{ issue }`, as every write answers. */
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

export function issueList(value: unknown): IssueListResult {
  const item = record(value, "list")
  if (typeof item.more !== "boolean") invalid("list more")
  return {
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

/**
 * An `issue.changed` frame: 1 to 64 cards whose change numbers rise past
 * `after`, a `cursor` that is the highest of them, all in one incarnation.
 */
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

const syncStates = new Set(["off", "idle", "syncing"])

/**
 * An `issue.sourceChanged` frame: where the followed project takes its
 * issues from now, and how its syncs stand. Each one replaces the last.
 */
export function issueSourceChangedFrame(
  value: unknown,
): Omit<IssueSourceChanged, "subscriptionId"> {
  const item = record(value, "source frame")
  const projectId = text(item.projectId, "source project")
  const source = record(item.source, "source")
  if (source.kind !== "nessa" && source.kind !== "github") invalid("source kind")
  if (source.state !== "pending" && source.state !== "armed") invalid("source state")
  if (source.repository !== undefined) text(source.repository, "source repository")
  if (source.repositoryId !== undefined)
    whole(source.repositoryId, "source repository id")
  const sync = record(item.sync, "source sync")
  if (typeof sync.state !== "string" || !syncStates.has(sync.state)) invalid("sync state")
  whole(sync.sourceVersion, "sync source version")
  return {
    projectId,
    source: source as unknown as IssueSourceChanged["source"],
    sync: sync as unknown as IssueSourceChanged["sync"],
  }
}
