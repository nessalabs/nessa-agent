import type {
  ChangeGuide,
  GithubFeedComment,
  GithubPullFile,
} from "@nessa/client/internal"
import { guideRequest } from "../../model/pull-guide"
import type { ConnectedFeed } from "../../ui/github-issues-context"
import type { GithubFeedCalls } from "../github-feed-gateway"
import { largePullFiles, smallPullFiles } from "./sample-pull-files"
import { sampleGuide } from "./sample-pull-guide"

const site = "mira/atlas-site"
const engine = "nessalabs/orbit-engine"
const viewer = "mira"
const minute = 60_000
const hour = 60 * minute
const partFiles = 30
const partBytes = 60_000
const sampleHead = "5a7c".repeat(10)

type Feed = Awaited<ReturnType<GithubFeedCalls["issues"]["getGithubFeed"]>>
type FeedPull = Feed["pullRequests"][number]
type FeedIssue = Feed["issues"][number]

function total(files: readonly GithubPullFile[], of: "additions" | "deletions") {
  return files.reduce((sum, file) => sum + file[of], 0)
}

interface SamplePull {
  readonly pull: Pick<FeedPull, "number" | "repository" | "title" | "branch"> &
    Partial<FeedPull>
  readonly body: string
  readonly files: readonly GithubPullFile[] | "unreachable"
  readonly earlierGuide?: ChangeGuide
  readonly hoursAgo: number
}

const pulls: readonly SamplePull[] = [
  {
    pull: {
      number: 482,
      repository: engine,
      title: "Give each running job a lease, so a lost worker frees its work",
      branch: "leases",
      reviewers: ["sam", "ines"],
      comments: 14,
      labels: ["scheduler", "breaking"],
      linkedIssue: 471,
    },
    body: `A job used to belong to a worker until the worker said it was done. When a worker died, its jobs stayed taken forever.

Now a worker holds a **lease** for 30 seconds and renews it while it works. A lease that runs out puts the job back in the queue.

- a worker gives its name to \`Scheduler.next\` and gets a \`Lease\`
- every handler renews its lease before it writes
- the running set is gone

| Case | Before | After |
| --- | --- | --- |
| Worker stops | job is stuck | job is free after 30 s |
| Worker is slow | two could run | the lease is renewed |
`,
    files: largePullFiles,
    hoursAgo: 1,
  },
  {
    pull: {
      number: 31,
      repository: site,
      title: "Show the whole hero image on phones",
      branch: "hero-on-phones",
      author: "sam",
      review: "approved",
      reviewers: [viewer],
      comments: 2,
      linkedIssue: 12,
    },
    body: "The picture keeps its shape instead of a fixed height, so phones no longer crop it.",
    files: smallPullFiles,
    earlierGuide: sampleGuide("Show the whole hero image", smallPullFiles.slice(0, 1)),
    hoursAgo: 5,
  },
  {
    pull: {
      number: 479,
      repository: engine,
      title: "Try a faster clock source",
      branch: "clock-source",
      state: "draft",
      checks: "pending",
    },
    body: "",
    files: smallPullFiles.slice(0, 1),
    hoursAgo: 30,
  },
  {
    pull: {
      number: 477,
      repository: engine,
      title: "Move the ledger to its own package",
      branch: "ledger-package",
      author: "ines",
      review: "changes",
      reviewers: [viewer],
      checks: "fail",
      checkRuns: [{ name: "Unit tests", status: "fail", detail: "3 failed" }],
      hasConflicts: true,
    },
    body: "GitHub doesn't answer for the code of this one, to show what that looks like.",
    files: "unreachable",
    hoursAgo: 52,
  },
  {
    pull: {
      number: 470,
      repository: engine,
      title: "Count retries once",
      branch: "count-retries",
      state: "merged",
      review: "approved",
    },
    body: "Retries were counted by the queue and by the worker.",
    files: largePullFiles.slice(-3),
    hoursAgo: 90,
  },
]

const issueTitles: readonly (readonly [string, number, string, readonly string[]])[] = [
  [engine, 471, "Jobs stay taken when a worker dies", ["bug", "scheduler"]],
  [site, 12, "Fix the hero image on small screens", ["bug"]],
  [site, 11, "Frost dates come out a week early", []],
]

function pullsAt(now: number): FeedPull[] {
  return pulls.map(({ pull, files, hoursAgo }) => ({
    state: "open",
    review: "required",
    reviewers: [],
    checks: "pass",
    checkRuns: [],
    author: viewer,
    base: "main",
    additions: files === "unreachable" ? 640 : total(files, "additions"),
    deletions: files === "unreachable" ? 598 : total(files, "deletions"),
    hasConflicts: false,
    comments: 0,
    labels: [],
    createdAtMs: now - hoursAgo * hour - 20 * hour,
    updatedAtMs: now - hoursAgo * hour,
    url: `https://github.com/${pull.repository}/pull/${pull.number}`,
    ...pull,
  }))
}

function issuesAt(now: number): FeedIssue[] {
  return issueTitles.map(([repository, number, title, labels], at) => ({
    number,
    repository,
    title,
    state: "open",
    labels: [...labels],
    author: viewer,
    comments: 0,
    createdAtMs: now - (at + 2) * hour,
    updatedAtMs: now - (at + 1) * hour,
    url: `https://github.com/${repository}/issues/${number}`,
  }))
}

function unreachable(): never {
  throw Object.assign(new Error("GitHub is out of reach"), { code: "github_unreachable" })
}

export function samplePart(files: readonly GithubPullFile[], after = 0) {
  const items: GithubPullFile[] = []
  let bytes = 0
  for (const file of files.slice(after, after + partFiles)) {
    bytes += JSON.stringify(file).length
    if (items.length > 0 && bytes > partBytes) break
    items.push(file)
  }
  const next = after + items.length
  return {
    items,
    head: sampleHead,
    ...(next < files.length ? { next } : {}),
  }
}

export function sampleGithubFeed({
  now,
  after,
  onAnswered,
}: {
  readonly now: () => number
  readonly after: (ms: number, run: () => void) => () => void
  readonly onAnswered: (listener: (asked: string) => void) => void
}): ConnectedFeed {
  const written = new Map<
    SamplePull["pull"],
    { readonly guide: ChangeGuide; readonly head: string }
  >(
    pulls.flatMap(({ pull, earlierGuide }) =>
      earlierGuide ? [[pull, { guide: earlierGuide, head: "earlier" }] as const] : [],
    ),
  )
  onAnswered((asked) => {
    const held = pulls.find(
      ({ pull }) => guideRequest(pull.repository, pull.number) === asked,
    )
    if (held && held.files !== "unreachable")
      written.set(held.pull, {
        guide: sampleGuide(held.pull.title, held.files),
        head: sampleHead,
      })
  })
  const comments = new Map<string, GithubFeedComment[]>()
  const wait = () => new Promise<void>((done) => after(120, done))
  const pullOf = (repository: string, number: number) =>
    pulls.find(
      (each) => each.pull.repository === repository && each.pull.number === number,
    )
  const issues: GithubFeedCalls["issues"] = {
    getGithubFeed: async () => ({
      viewerLogin: viewer,
      repositories: [engine, site],
      issues: issuesAt(now()),
      pullRequests: pullsAt(now()),
      moreIssuesIn: [],
      morePullRequestsIn: [],
      truncated: false,
      fetchedAtMs: now(),
    }),
    listGithubIssues: async ({ repository }) => ({
      items: issuesAt(now()).filter((issue) => issue.repository === repository),
    }),
    getGithubDescription: async ({ repository, number }) => ({
      body: pullOf(repository, number)?.body ?? "",
      truncated: false,
    }),
    async getGithubPull({ repository, number }) {
      await wait()
      const held = pullOf(repository, number)
      const pull = pullsAt(now()).find(
        (each) => each.repository === repository && each.number === number,
      )
      if (!held || !pull || held.files === "unreachable") return unreachable()
      return {
        pull,
        checksComplete: true,
        head: sampleHead,
        body: held.body,
        bodyTruncated: false,
        reviews: [],
        reviewsTruncated: false,
        notesComplete: true,
        mergeable: "ready",
        methods: ["squash"],
      }
    },
    async findGithubPull({ repository, branch }) {
      await wait()
      const pull = pullsAt(now()).find(
        (each) => each.repository === repository && each.branch === branch,
      )
      return pull ? { found: { pull, checksComplete: true, mergeable: "ready" } } : {}
    },
    async listGithubPullFiles({ repository, number, after: from }) {
      await wait()
      const files = pullOf(repository, number)?.files ?? "unreachable"
      return files === "unreachable" ? unreachable() : samplePart(files, from)
    },
    listGithubComments: async ({ repository, number }) => ({
      items: comments.get(`${repository}#${number}`) ?? [],
      truncated: false,
    }),
    async addGithubComment({ repository, number, body }) {
      const key = `${repository}#${number}`
      const held = comments.get(key) ?? []
      const comment: GithubFeedComment = {
        id: held.length + 1,
        author: viewer,
        body,
        createdAtMs: now(),
        updatedAtMs: now(),
        likesCount: 0,
        url: `https://github.com/${key.replace("#", "/pull/")}`,
      }
      comments.set(key, [...held, comment])
      return { comment }
    },
    addGithubReaction: async ({ content }) => ({ id: 1, content, created: true }),
    removeGithubReaction: async () => ({ removed: true }),
  }
  const sessions: GithubFeedCalls["sessions"] = {
    async getPullGuide({ repository, number, head }) {
      await wait()
      const pull = pullOf(repository, number)?.pull
      const held = pull && written.get(pull)
      return held
        ? { guide: held.guide, current: held.head === head }
        : { current: false }
    },
  }
  return async () => ({ issues, sessions })
}
