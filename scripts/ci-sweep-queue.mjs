import { execFileSync } from "node:child_process"
import { pathToFileURL } from "node:url"

export const WAITING_STATUSES = ["queued", "pending", "waiting", "requested"]

export const hasStarted = (jobs) =>
  jobs.some((job) => !WAITING_STATUSES.includes(job.status))

export function mainSweepPlan(runs) {
  const waiting = runs.filter(
    (run) =>
      run.head_branch === "main" &&
      run.event === "push" &&
      WAITING_STATUSES.includes(run.status),
  )
  const newestByWorkflow = new Map()
  for (const run of waiting) {
    const newest = newestByWorkflow.get(run.workflow_id)
    if (!newest || isNewer(run, newest)) newestByWorkflow.set(run.workflow_id, run)
  }
  return waiting
    .filter((run) => newestByWorkflow.get(run.workflow_id) !== run)
    .map((run) => ({
      id: run.id,
      workflow: run.name,
      sha: run.head_sha,
      replacedBy: newestByWorkflow.get(run.workflow_id).head_sha,
    }))
}

const UNFINISHED_STATUSES = [...WAITING_STATUSES, "in_progress"]
const PULL_REQUEST_EVENTS = ["pull_request", "pull_request_review"]

const branchKey = (repository, branch) => `${repository}\n${branch}`

export function closedPullSweepPlan(runs, openPulls, ownRunId) {
  const open = new Set(
    openPulls
      .filter((pull) => pull.head.repo)
      .map((pull) => branchKey(pull.head.repo.full_name, pull.head.ref)),
  )
  return runs
    .filter(
      (run) =>
        run.id !== ownRunId &&
        PULL_REQUEST_EVENTS.includes(run.event) &&
        UNFINISHED_STATUSES.includes(run.status) &&
        run.head_repository &&
        !open.has(branchKey(run.head_repository.full_name, run.head_branch)),
    )
    .map((run) => ({
      id: run.id,
      workflow: run.name,
      sha: run.head_sha,
      closedBranch: `${run.head_repository.owner.login}:${run.head_branch}`,
    }))
}

function isNewer(run, other) {
  if (run.created_at !== other.created_at) return run.created_at > other.created_at
  return run.id > other.id
}

const stillSwept = (planned, status) =>
  (planned.closedBranch ? UNFINISHED_STATUSES : WAITING_STATUSES).includes(status)

const CONFLICT = "409"

export function answeredStatus(failure) {
  try {
    return JSON.parse(failure.stdout).status ?? null
  } catch {
    return null
  }
}

export const GH_API_MAX_BUFFER = 32 * 1024 * 1024

function gh(args) {
  return execFileSync("gh", ["api", ...args], {
    encoding: "utf8",
    maxBuffer: GH_API_MAX_BUFFER,
  })
}

function everyPage(path, read) {
  const items = new Map()
  for (let page = 1; ; page += 1) {
    const found = read(JSON.parse(gh([`${path}&per_page=100&page=${page}`])))
    for (const item of found) items.set(item.id, item)
    if (found.length < 100) return [...items.values()]
  }
}

function runsIn(repository, statuses, filter) {
  const runs = new Map()
  for (const status of statuses)
    for (const run of everyPage(
      `repos/${repository}/actions/runs?${filter}&status=${status}`,
      (answer) => answer.workflow_runs,
    ))
      runs.set(run.id, run)
  return [...runs.values()]
}

export function whyLeftAlone(run, repository, read) {
  const { status } = read(`repos/${repository}/actions/runs/${run.id}`)
  if (!stillSwept(run, status)) return `is ${status} now`
  if (!run.closedBranch) {
    const { jobs } = read(
      `repos/${repository}/actions/runs/${run.id}/jobs?filter=latest&per_page=100`,
    )
    return hasStarted(jobs) ? "has started its jobs" : null
  }
  const head = encodeURIComponent(run.closedBranch)
  const openPulls = read(`repos/${repository}/pulls?state=open&head=${head}`)
  return openPulls.length > 0 ? "has an open pull request" : null
}

function planned(repository, ownRunId) {
  const main = runsIn(repository, WAITING_STATUSES, "branch=main&event=push")
  const pulls = PULL_REQUEST_EVENTS.flatMap((event) =>
    runsIn(repository, UNFINISHED_STATUSES, `event=${event}`),
  )
  const openPulls = everyPage(`repos/${repository}/pulls?state=open`, (answer) => answer)
  return [...mainSweepPlan(main), ...closedPullSweepPlan(pulls, openPulls, ownRunId)]
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const repository = process.env.GITHUB_REPOSITORY
  if (!repository) {
    process.stderr.write("GITHUB_REPOSITORY is required\n")
    process.exit(2)
  }
  const dryRun = process.argv.includes("--dry-run")
  const plan = planned(repository, Number(process.env.GITHUB_RUN_ID))
  let failed = 0
  let skipped = 0
  for (const run of plan) {
    if (!dryRun)
      try {
        const reason = whyLeftAlone(run, repository, (path) => JSON.parse(gh([path])))
        if (reason) {
          process.stderr.write(`run ${run.id} ${reason}, left alone\n`)
          skipped += 1
          continue
        }
        gh(["-X", "POST", `repos/${repository}/actions/runs/${run.id}/cancel`])
      } catch (error) {
        if (answeredStatus(error) === CONFLICT) {
          process.stderr.write(`GitHub will not cancel run ${run.id}, left alone\n`)
          skipped += 1
          continue
        }
        failed += 1
        process.stderr.write(`could not cancel run ${run.id}: ${error.message}\n`)
        continue
      }
    process.stdout.write(`${JSON.stringify({ ...run, cancelled: !dryRun })}\n`)
  }
  process.stderr.write(
    `${plan.length - failed - skipped} of ${plan.length} runs nobody needs ${dryRun ? "would be cancelled" : "cancelled"}\n`,
  )
  if (failed > 0) process.exitCode = 1
}
