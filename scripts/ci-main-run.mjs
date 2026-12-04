import { execFileSync } from "node:child_process"
import { pathToFileURL } from "node:url"

export const FULL_RUN_WINDOW_MS = 60 * 60 * 1000

export function mainRunPlan({
  sha,
  newest,
  lastFullStartMs,
  nowMs,
  windowMs = FULL_RUN_WINDOW_MS,
}) {
  if (sha === newest) return { plan: "full", reason: "this commit is main's tip" }
  if (lastFullStartMs !== null && nowMs - lastFullStartMs <= windowMs)
    return {
      plan: "superseded",
      reason: `main is at ${newest}, and a main run started full work ${Math.round((nowMs - lastFullStartMs) / 60000)} minutes ago`,
    }
  return {
    plan: "full",
    reason: `main is at ${newest}, but no main run started full work in the last ${Math.round(windowMs / 60000)} minutes`,
  }
}

export function didFullWork(jobs) {
  const contract = jobs.find((job) => job.name === "gateway-contract")
  return Boolean(contract) && contract.conclusion !== "skipped"
}

function gh(path) {
  return JSON.parse(execFileSync("gh", ["api", path], { encoding: "utf8" }))
}

function lastFullStart(repository, workflow, runId, nowMs, windowMs) {
  const { workflow_runs: runs } = gh(
    `repos/${repository}/actions/workflows/${workflow}/runs?branch=main&event=push&per_page=50`,
  )
  const recent = runs
    .filter((run) => String(run.id) !== String(runId) && run.run_started_at)
    .map((run) => ({ id: run.id, startedMs: Date.parse(run.run_started_at) }))
    .filter((run) => nowMs - run.startedMs <= windowMs)
    .sort((a, b) => b.startedMs - a.startedMs)
  for (const run of recent) {
    const { jobs } = gh(`repos/${repository}/actions/runs/${run.id}/jobs?per_page=100`)
    if (didFullWork(jobs)) return run.startedMs
  }
  return null
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  const repository = process.env.GITHUB_REPOSITORY
  const sha = process.env.GITHUB_SHA
  const runId = process.env.GITHUB_RUN_ID
  const workflow = process.env.WORKFLOW_FILE ?? "local-auth.yml"
  if (!repository || !sha || !runId) {
    process.stderr.write("GITHUB_REPOSITORY, GITHUB_SHA and GITHUB_RUN_ID are required\n")
    process.exit(2)
  }
  const nowMs = Date.now()
  const newest = gh(`repos/${repository}/commits/main`).sha
  const plan = mainRunPlan({
    sha,
    newest,
    lastFullStartMs:
      sha === newest
        ? null
        : lastFullStart(repository, workflow, runId, nowMs, FULL_RUN_WINDOW_MS),
    nowMs,
  })
  process.stderr.write(`${plan.reason}\n`)
  process.stdout.write(`${plan.plan}\n`)
}
