import { execFileSync } from "node:child_process"
import { pathToFileURL } from "node:url"

export const WAITING_STATUSES = ["queued", "pending", "waiting", "requested"]

export function sweepPlan(runs) {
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

function isNewer(run, other) {
  if (run.created_at !== other.created_at) return run.created_at > other.created_at
  return run.id > other.id
}

export const GH_API_MAX_BUFFER = 32 * 1024 * 1024

function gh(args) {
  return execFileSync("gh", ["api", ...args], {
    encoding: "utf8",
    maxBuffer: GH_API_MAX_BUFFER,
  })
}

function waitingMainRuns(repository) {
  const runs = new Map()
  for (const status of WAITING_STATUSES)
    for (let page = 1; ; page += 1) {
      const { workflow_runs: found } = JSON.parse(
        gh([
          `repos/${repository}/actions/runs?branch=main&event=push&status=${status}&per_page=100&page=${page}`,
        ]),
      )
      for (const run of found) runs.set(run.id, run)
      if (found.length < 100) break
    }
  return [...runs.values()]
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const repository = process.env.GITHUB_REPOSITORY
  if (!repository) {
    process.stderr.write("GITHUB_REPOSITORY is required\n")
    process.exit(2)
  }
  const dryRun = process.argv.includes("--dry-run")
  const plan = sweepPlan(waitingMainRuns(repository))
  let failed = 0
  let skipped = 0
  for (const run of plan) {
    if (!dryRun)
      try {
        const { status } = JSON.parse(gh([`repos/${repository}/actions/runs/${run.id}`]))
        if (!WAITING_STATUSES.includes(status)) {
          process.stderr.write(`run ${run.id} is ${status} now, left alone\n`)
          skipped += 1
          continue
        }
        gh(["-X", "POST", `repos/${repository}/actions/runs/${run.id}/cancel`])
      } catch (error) {
        failed += 1
        process.stderr.write(`could not cancel run ${run.id}: ${error.message}\n`)
        continue
      }
    process.stdout.write(`${JSON.stringify({ ...run, cancelled: !dryRun })}\n`)
  }
  process.stderr.write(
    `${plan.length - failed - skipped} of ${plan.length} waiting main runs ${dryRun ? "would be cancelled" : "cancelled"}\n`,
  )
  if (failed > 0) process.exitCode = 1
}
