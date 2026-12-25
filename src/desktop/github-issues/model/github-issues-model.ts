export interface RawFeedCheckRun {
  readonly name: string
  readonly status: string
  readonly detail: string
  readonly durationSeconds?: number
  readonly url?: string
}

export interface RawFeedIssue {
  readonly number: number
  readonly repository: string
  readonly title: string
  readonly state: string
  readonly labels: readonly string[]
  readonly assignee?: string
  readonly author: string
  readonly comments: number
  readonly linkedPr?: string
  readonly createdAtMs: number
  readonly updatedAtMs: number
  readonly url: string
}

export interface RawFeedPull {
  readonly number: number
  readonly repository: string
  readonly title: string
  readonly state: string
  readonly review: string
  readonly reviewers: readonly string[]
  readonly checks: string
  readonly checkRuns: readonly RawFeedCheckRun[]
  readonly author: string
  readonly branch: string
  readonly base: string
  readonly additions: number
  readonly deletions: number
  readonly linkedIssue?: number
  readonly hasConflicts: boolean
  readonly comments: number
  readonly labels: readonly string[]
  readonly createdAtMs: number
  readonly updatedAtMs: number
  readonly url: string
}

export interface RawFeedResult {
  readonly viewerLogin: string
  readonly repositories: readonly string[]
  readonly issues: readonly RawFeedIssue[]
  readonly pullRequests: readonly RawFeedPull[]
  readonly moreIssuesIn: readonly string[]
  readonly morePullRequestsIn: readonly string[]
  readonly fetchedAtMs: number
}

export type FeedKind = "issue" | "pr"

export type IssueState = "open" | "closed"
export type PullState = "open" | "draft" | "merged" | "closed"
export type ReviewStatus = "required" | "changes" | "approved"
export type ChecksStatus = "pass" | "fail" | "pending"

export type SortKey = "updated" | "created" | "comments"
export type IssueGroupKey = "repo" | "label" | "assignee" | "none"
export type PrGroupKey = "none" | "repo" | "author"

export type PrBucketId =
  "all" | "review" | "changes" | "ready" | "yours" | "waiting" | "drafts"

export interface CheckRunItem {
  readonly name: string
  readonly status: ChecksStatus
  readonly detail: string
  readonly durationSeconds?: number
  readonly url?: string
}

export interface GithubIssueItem {
  readonly kind: "issue"
  readonly key: string
  readonly number: number
  readonly repo: string
  readonly fullRepo: string
  readonly title: string
  readonly state: IssueState
  readonly open: boolean
  readonly labels: readonly string[]
  readonly assignee: string | null
  readonly author: string
  readonly comments: number
  readonly linkedPr: string | null
  readonly createdAtMs: number
  readonly updatedAtMs: number
  readonly url: string
}

export interface GithubPullItem {
  readonly kind: "pr"
  readonly key: string
  readonly number: number
  readonly repo: string
  readonly fullRepo: string
  readonly title: string
  readonly state: PullState
  readonly open: boolean
  readonly review: ReviewStatus
  readonly reviewers: readonly string[]
  readonly checks: ChecksStatus
  readonly checkRuns: readonly CheckRunItem[]
  readonly author: string
  readonly branch: string
  readonly base: string
  readonly additions: number
  readonly deletions: number
  readonly linkedIssue: number | null
  readonly hasConflicts: boolean
  readonly comments: number
  readonly labels: readonly string[]
  readonly createdAtMs: number
  readonly updatedAtMs: number
  readonly url: string
}

export type FeedItem = GithubIssueItem | GithubPullItem

export interface GithubFeedData {
  readonly viewerLogin: string
  readonly repositories: readonly string[]
  readonly issues: readonly GithubIssueItem[]
  readonly pulls: readonly GithubPullItem[]
  readonly moreIssuesIn: readonly string[]
  readonly morePullsIn: readonly string[]
  readonly fetchedAtMs: number
}

export interface IssueShowFlags {
  readonly labels: boolean
  readonly comments: boolean
  readonly assignee: boolean
  readonly repo: boolean
}

export interface PrShowFlags {
  readonly checks: boolean
  readonly conflicts: boolean
  readonly review: boolean
  readonly comments: boolean
  readonly repo: boolean
}

export type FilterMap = Readonly<Record<string, readonly string[]>>

export interface BucketMeta {
  readonly id: PrBucketId
  readonly label: string
  readonly dot: string | null
}

export const PR_BUCKETS: readonly BucketMeta[] = [
  { id: "all", label: "All", dot: null },
  { id: "review", label: "Needs your review", dot: "var(--gh-purple)" },
  { id: "changes", label: "Changes requested", dot: "var(--gh-red)" },
  { id: "ready", label: "Ready to merge", dot: "var(--gh-green)" },
  { id: "yours", label: "Your PRs", dot: "var(--gh-muted)" },
  { id: "waiting", label: "Waiting on others", dot: "var(--gh-faint)" },
  { id: "drafts", label: "Drafts", dot: "var(--gh-ghost)" },
]

export const DEFAULT_BUCKET_ORDER: readonly Exclude<PrBucketId, "all">[] = [
  "review",
  "changes",
  "ready",
  "yours",
  "waiting",
  "drafts",
]

export const REVIEW_LABELS: Readonly<Record<ReviewStatus, string>> = {
  required: "Review required",
  changes: "Changes requested",
  approved: "Approved",
}

export const CHECKS_LABELS: Readonly<Record<ChecksStatus, string>> = {
  pass: "Checks passing",
  fail: "Checks failing",
  pending: "Checks running",
}

export const SORT_LABELS: Readonly<Record<SortKey, string>> = {
  updated: "Recently updated",
  created: "Newest",
  comments: "Most discussed",
}

export const ISSUE_GROUP_LABELS: Readonly<Record<IssueGroupKey, string>> = {
  repo: "Repository",
  label: "Label",
  assignee: "Assignee",
  none: "No grouping",
}

export const PR_GROUP_LABELS: Readonly<Record<PrGroupKey, string>> = {
  none: "No grouping",
  repo: "Repository",
  author: "Author",
}

export const DEFAULT_ISSUE_SHOW: IssueShowFlags = {
  labels: true,
  comments: true,
  assignee: true,
  repo: true,
}

export const DEFAULT_PR_SHOW: PrShowFlags = {
  checks: true,
  conflicts: true,
  review: true,
  comments: true,
  repo: true,
}

export function shortRepoName(fullName: string): string {
  const slash = fullName.indexOf("/")
  return slash >= 0 ? fullName.slice(slash + 1) : fullName
}

function repoDisplayNames(repositories: readonly string[]): ReadonlyMap<string, string> {
  const counts = new Map<string, number>()
  for (const full of repositories) {
    const short = shortRepoName(full)
    counts.set(short, (counts.get(short) ?? 0) + 1)
  }
  const map = new Map<string, string>()
  for (const full of repositories) {
    const short = shortRepoName(full)
    map.set(full, (counts.get(short) ?? 0) > 1 ? full : short)
  }
  return map
}

function normalizeCheckRun(run: RawFeedCheckRun): CheckRunItem {
  const status: ChecksStatus =
    run.status === "fail" ? "fail" : run.status === "pending" ? "pending" : "pass"
  return {
    name: run.name,
    status,
    detail: run.detail,
    ...(run.durationSeconds !== undefined
      ? { durationSeconds: run.durationSeconds }
      : {}),
    ...(run.url !== undefined ? { url: run.url } : {}),
  }
}

function normalizeIssue(raw: RawFeedIssue, displayRepo: string): GithubIssueItem {
  const state: IssueState = raw.state === "closed" ? "closed" : "open"
  return {
    kind: "issue",
    key: `${raw.repository}#${raw.number}`,
    number: raw.number,
    repo: displayRepo,
    fullRepo: raw.repository,
    title: raw.title,
    state,
    open: state === "open",
    labels: raw.labels,
    assignee: raw.assignee ?? null,
    author: raw.author,
    comments: raw.comments,
    linkedPr: raw.linkedPr ?? null,
    createdAtMs: raw.createdAtMs,
    updatedAtMs: raw.updatedAtMs,
    url: raw.url,
  }
}

function normalizePull(raw: RawFeedPull, displayRepo: string): GithubPullItem {
  const state: PullState =
    raw.state === "draft" || raw.state === "merged" || raw.state === "closed"
      ? raw.state
      : "open"
  const review: ReviewStatus =
    raw.review === "approved" || raw.review === "changes" ? raw.review : "required"
  const checks: ChecksStatus =
    raw.checks === "fail" || raw.checks === "pending" ? raw.checks : "pass"
  return {
    kind: "pr",
    key: `${raw.repository}#${raw.number}`,
    number: raw.number,
    repo: displayRepo,
    fullRepo: raw.repository,
    title: raw.title,
    state,
    open: state === "open" || state === "draft",
    review,
    reviewers: raw.reviewers,
    checks,
    checkRuns: raw.checkRuns.map(normalizeCheckRun),
    author: raw.author,
    branch: raw.branch,
    base: raw.base,
    additions: raw.additions,
    deletions: raw.deletions,
    linkedIssue: raw.linkedIssue ?? null,
    hasConflicts: raw.hasConflicts,
    comments: raw.comments,
    labels: raw.labels,
    createdAtMs: raw.createdAtMs,
    updatedAtMs: raw.updatedAtMs,
    url: raw.url,
  }
}

export function fromGatewayFeed(result: RawFeedResult): GithubFeedData {
  const names = repoDisplayNames(result.repositories)
  const labelFor = (full: string) => names.get(full) ?? shortRepoName(full)
  return {
    viewerLogin: result.viewerLogin,
    repositories: result.repositories,
    issues: result.issues.map((issue) =>
      normalizeIssue(issue, labelFor(issue.repository)),
    ),
    pulls: result.pullRequests.map((pull) =>
      normalizePull(pull, labelFor(pull.repository)),
    ),
    moreIssuesIn: result.moreIssuesIn,
    morePullsIn: result.morePullRequestsIn,
    fetchedAtMs: result.fetchedAtMs,
  }
}

export interface ListedIssues {
  readonly repository: string
  readonly issues: readonly RawFeedIssue[]
  readonly complete: boolean
}

const linkRank = (state: string) =>
  state === "open" || state === "draft" ? 2 : state === "merged" ? 1 : 0

export function withListedIssues(
  feed: RawFeedResult,
  listed: readonly ListedIssues[],
): RawFeedResult {
  const keyOf = (issue: RawFeedIssue) => `${issue.repository}#${issue.number}`
  const pullFor = new Map<string, RawFeedResult["pullRequests"][number]>()
  for (const pull of feed.pullRequests) {
    if (pull.linkedIssue === undefined) continue
    const key = `${pull.repository}#${pull.linkedIssue}`
    const linked = pullFor.get(key)
    if (!linked || linkRank(pull.state) > linkRank(linked.state)) {
      pullFor.set(key, pull)
    }
  }
  const known = new Set(feed.issues.map(keyOf))
  const added = new Map<string, RawFeedIssue>()
  for (const issue of listed.flatMap((each) => each.issues)) {
    const key = keyOf(issue)
    if (known.has(key)) continue
    const pull = pullFor.get(key)
    added.set(
      key,
      pull ? { ...issue, linkedPr: `${pull.repository}#${pull.number}` } : issue,
    )
  }
  const complete = new Set(
    listed.filter((each) => each.complete).map((each) => each.repository),
  )
  return {
    ...feed,
    issues: [...feed.issues, ...added.values()],
    moreIssuesIn: feed.moreIssuesIn.filter((repository) => !complete.has(repository)),
  }
}

export function sameLogin(a: string, b: string): boolean {
  return a.toLowerCase() === b.toLowerCase()
}

export function safeHttpsUrl(url: string | undefined): string | null {
  if (!url) return null
  try {
    const parsed = new URL(url)
    return parsed.protocol === "https:" ? parsed.toString() : null
  } catch {
    return null
  }
}

export function bucketOf(
  pull: GithubPullItem,
  viewerLogin: string,
): Exclude<PrBucketId, "all"> {
  if (pull.state === "draft") return "drafts"
  if (pull.review === "changes") return "changes"
  if (pull.review === "approved" && !pull.hasConflicts && pull.checks !== "fail")
    return "ready"
  if (viewerLogin && sameLogin(pull.author, viewerLogin)) return "yours"
  if (viewerLogin && pull.reviewers.some((r) => sameLogin(r, viewerLogin)))
    return "review"
  return "waiting"
}

export function initialsOf(login: string): string {
  const parts = login
    .replace(/^@/, "")
    .split(/[\s._-]+/)
    .filter(Boolean)
  if (parts.length >= 2) {
    const first = parts[0]?.[0] ?? ""
    const second = parts[1]?.[0] ?? ""
    return `${first}${second}`.toUpperCase()
  }
  const clean = parts[0] ?? login
  return clean.slice(0, 2).toUpperCase() || "?"
}

export function formatAge(timestampMs: number, nowMs: number): string {
  const diffMs = Math.max(0, nowMs - timestampMs)
  const minutes = Math.round(diffMs / 60_000)
  if (minutes < 60) return `${Math.max(1, minutes)}m`
  const hours = Math.round(diffMs / 3_600_000)
  if (hours < 24) return `${hours}h`
  const days = Math.round(diffMs / 86_400_000)
  if (days < 7) return `${days}d`
  return `${Math.round(days / 7)}w`
}

export function formatDuration(seconds: number | undefined): string {
  if (seconds === undefined) return ""
  if (seconds < 60) return `${seconds}s`
  const mins = Math.floor(seconds / 60)
  const rem = seconds % 60
  return `${mins}m ${String(rem).padStart(2, "0")}s`
}

export type FilterFieldIcon =
  | "repo"
  | "label"
  | "assignee"
  | "author"
  | "pr"
  | "review"
  | "reviewer"
  | "checks"
  | "conflicts"
  | "draft"

export interface FilterFieldSpec<T extends FeedItem> {
  readonly id: string
  readonly label: string
  readonly icon: FilterFieldIcon
  readonly values: () => readonly string[]
  readonly get: (item: T) => readonly string[]
  readonly format: (value: string) => string
}

function uniqueSorted(values: readonly string[]): readonly string[] {
  return [...new Set(values)].sort((a, b) => a.localeCompare(b))
}

export function issueFilterFields(
  issues: readonly GithubIssueItem[],
): readonly FilterFieldSpec<GithubIssueItem>[] {
  const people = uniqueSorted(
    issues.flatMap((i) => (i.assignee ? [i.author, i.assignee] : [i.author])),
  )
  return [
    {
      id: "repo",
      label: "Repository",
      icon: "repo",
      values: () => uniqueSorted(issues.map((i) => i.repo)),
      get: (i) => [i.repo],
      format: (v) => v,
    },
    {
      id: "label",
      label: "Label",
      icon: "label",
      values: () => uniqueSorted(issues.flatMap((i) => i.labels)),
      get: (i) => i.labels,
      format: (v) => v,
    },
    {
      id: "assignee",
      label: "Assignee",
      icon: "assignee",
      values: () => [...people, "none"],
      get: (i) => [i.assignee ?? "none"],
      format: (v) => (v === "none" ? "Unassigned" : v),
    },
    {
      id: "author",
      label: "Author",
      icon: "author",
      values: () => uniqueSorted(issues.map((i) => i.author)),
      get: (i) => [i.author],
      format: (v) => v,
    },
    {
      id: "pr",
      label: "Linked PR",
      icon: "pr",
      values: () => ["linked", "none"],
      get: (i) => [i.linkedPr ? "linked" : "none"],
      format: (v) => (v === "linked" ? "Has linked PR" : "No linked PR"),
    },
  ]
}

export function pullFilterFields(
  pulls: readonly GithubPullItem[],
  viewerLogin: string,
  extraParticipants: readonly string[] = [],
): readonly FilterFieldSpec<GithubPullItem>[] {
  const reviewers = uniqueSorted([
    ...pulls.flatMap((p) => p.reviewers),
    ...pulls.map((p) => p.author),
    ...extraParticipants,
    ...(viewerLogin ? [viewerLogin] : []),
  ])
  return [
    {
      id: "review",
      label: "Review",
      icon: "review",
      values: () => ["required", "changes", "approved"],
      get: (p) => [p.review],
      format: (v) =>
        Object.hasOwn(REVIEW_LABELS, v) ? REVIEW_LABELS[v as ReviewStatus] : v,
    },
    {
      id: "reviewer",
      label: "Reviewer",
      icon: "reviewer",
      values: () => reviewers,
      get: (p) => p.reviewers,
      format: (v) => (viewerLogin && sameLogin(v, viewerLogin) ? "Me" : v),
    },
    {
      id: "checks",
      label: "Checks",
      icon: "checks",
      values: () => ["pass", "fail", "pending"],
      get: (p) => [p.checks],
      format: (v) =>
        Object.hasOwn(CHECKS_LABELS, v) ? CHECKS_LABELS[v as ChecksStatus] : v,
    },
    {
      id: "conflicts",
      label: "Merge conflicts",
      icon: "conflicts",
      values: () => ["yes", "no"],
      get: (p) => [p.hasConflicts ? "yes" : "no"],
      format: (v) => (v === "yes" ? "Has conflicts" : "No conflicts"),
    },
    {
      id: "repo",
      label: "Repository",
      icon: "repo",
      values: () => uniqueSorted(pulls.map((p) => p.repo)),
      get: (p) => [p.repo],
      format: (v) => v,
    },
    {
      id: "author",
      label: "Author",
      icon: "author",
      values: () => uniqueSorted(pulls.map((p) => p.author)),
      get: (p) => [p.author],
      format: (v) => (viewerLogin && sameLogin(v, viewerLogin) ? "Me" : v),
    },
    {
      id: "draft",
      label: "Draft",
      icon: "draft",
      values: () => ["draft", "ready"],
      get: (p) => [p.state === "draft" ? "draft" : "ready"],
      format: (v) => (v === "draft" ? "Drafts only" : "Ready for review"),
    },
  ]
}

export function matchesFilters<T extends FeedItem>(
  item: T,
  query: string,
  filters: FilterMap,
  fields: readonly FilterFieldSpec<T>[],
): boolean {
  const q = query.trim().toLowerCase()
  if (q) {
    const branch = item.kind === "pr" ? item.branch : ""
    const haystack =
      `${item.title} ${item.number} ${item.repo} ${item.fullRepo} ${branch}`.toLowerCase()
    if (!haystack.includes(q)) return false
  }
  for (const field of fields) {
    const chosen = Object.hasOwn(filters, field.id) ? filters[field.id] : undefined
    if (!chosen || chosen.length === 0) continue
    const itemVals = field.get(item)
    if (!itemVals.some((val) => chosen.includes(val))) return false
  }
  return true
}

export function sortItems<T extends FeedItem>(items: readonly T[], sort: SortKey): T[] {
  return [...items].sort((a, b) => {
    if (sort === "updated") return b.updatedAtMs - a.updatedAtMs
    if (sort === "created") return b.createdAtMs - a.createdAtMs
    return b.comments - a.comments
  })
}

export function groupItems<T extends FeedItem>(
  items: readonly T[],
  groupBy: IssueGroupKey | PrGroupKey,
  kind: FeedKind,
): readonly [string, readonly T[]][] {
  if (groupBy === "none") {
    return [[kind === "issue" ? "All issues" : "All pull requests", items]]
  }
  const map = new Map<string, T[]>()
  for (const item of items) {
    let keys: readonly string[]
    if (groupBy === "repo") {
      keys = [item.repo]
    } else if (groupBy === "label") {
      keys = item.labels.length > 0 ? item.labels : ["No label"]
    } else if (groupBy === "assignee" && item.kind === "issue") {
      keys = [item.assignee ?? "Unassigned"]
    } else {
      keys = [item.author]
    }
    for (const key of keys) {
      const bucket = map.get(key)
      if (bucket) bucket.push(item)
      else map.set(key, [item])
    }
  }
  return [...map.entries()].sort((a, b) => b[1].length - a[1].length)
}

export function toggleFilterValue(
  filters: FilterMap,
  fieldId: string,
  value: string,
): FilterMap {
  const prev = Object.hasOwn(filters, fieldId) ? (filters[fieldId] ?? []) : []
  const next = prev.includes(value) ? prev.filter((v) => v !== value) : [...prev, value]
  if (next.length === 0) {
    const rest: Record<string, readonly string[]> = {}
    for (const [k, v] of Object.entries(filters)) {
      if (k !== fieldId) rest[k] = v
    }
    return rest
  }
  return { ...filters, [fieldId]: next }
}

export function removeFilterField(filters: FilterMap, fieldId: string): FilterMap {
  const rest: Record<string, readonly string[]> = {}
  for (const [k, v] of Object.entries(filters)) {
    if (k !== fieldId) rest[k] = v
  }
  return rest
}

export function findLinkedIssue(
  pull: GithubPullItem,
  issues: readonly GithubIssueItem[],
): GithubIssueItem | null {
  if (pull.linkedIssue === null) return null
  return (
    issues.find((i) => i.number === pull.linkedIssue && i.fullRepo === pull.fullRepo) ??
    null
  )
}

export function findLinkedPull(
  issue: GithubIssueItem,
  pulls: readonly GithubPullItem[],
): GithubPullItem | null {
  if (!issue.linkedPr) return null
  return pulls.find((p) => p.key === issue.linkedPr) ?? null
}
