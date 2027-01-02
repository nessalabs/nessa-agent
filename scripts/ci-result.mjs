#!/usr/bin/env node
import { pathToFileURL } from "node:url"

export const ALWAYS_RUN = ["changes", "state-models", "workflows"]

export const PLANNED_SKIPS = {
  "windows-server-tests": "windows",
  "sdk-domain-coverage": "sdk",
  "conversation-checks": "full",
  "linux-desktop": "full",
  evals: "full",
  "macos-rust-tests": "platform_tests",
  "local-auth": "windows",
}

const CONTROLS = { job: "model-controls", decidedBy: "state-models" }

function skippedControls(job, needs) {
  if (job !== CONTROLS.job || !Object.hasOwn(needs, CONTROLS.decidedBy)) return false
  const decided = needs[CONTROLS.decidedBy]
  return jobResult(decided) === "success" && decided.outputs?.controls === "false"
}

function failure(job, result, reason) {
  return { job, result, reason }
}

function jobResult(outcome) {
  if (!outcome || typeof outcome !== "object") return "missing"
  return typeof outcome.result === "string" ? outcome.result : "missing"
}

export function evaluateChecks(needs) {
  if (needs === null || typeof needs !== "object" || Array.isArray(needs)) {
    return {
      ok: false,
      failures: [failure("(needs)", "invalid", "needs must be an object")],
    }
  }
  if (!Object.hasOwn(needs, "changes")) {
    return {
      ok: false,
      failures: [failure("changes", "missing", "classification did not run")],
    }
  }
  const changes = needs.changes
  const changesResult = jobResult(changes)
  if (changesResult !== "success") {
    return {
      ok: false,
      failures: [failure("changes", changesResult, "classification did not succeed")],
    }
  }
  const outputs = changes && typeof changes === "object" ? changes.outputs : undefined
  const code =
    outputs && typeof outputs === "object" && Object.hasOwn(outputs, "code")
      ? outputs.code
      : undefined
  if (code !== "true" && code !== "false") {
    return {
      ok: false,
      failures: [failure("changes", "success", "classification code is missing")],
    }
  }
  const documentationOnly = code === "false"
  const failures = []
  for (const [job, outcome] of Object.entries(needs)) {
    if (job === "changes") continue
    const result = jobResult(outcome)
    if (result === "success") continue
    if (documentationOnly && result === "skipped" && !ALWAYS_RUN.includes(job)) continue
    const plannedOutput = Object.hasOwn(PLANNED_SKIPS, job)
      ? PLANNED_SKIPS[job]
      : undefined
    const planned =
      plannedOutput !== undefined &&
      Object.hasOwn(outputs, plannedOutput) &&
      outputs[plannedOutput] === "false"
    if (!documentationOnly && result === "skipped" && planned) continue
    if (result === "skipped" && skippedControls(job, needs)) continue
    failures.push(
      failure(
        job,
        result,
        documentationOnly
          ? "a documentation-only run may skip compile jobs, not this one"
          : "a code change requires this job to run and pass",
      ),
    )
  }
  return { ok: failures.length === 0, failures }
}

function report(result, stdout, stderr) {
  stdout.write(`${JSON.stringify(result)}\n`)
  for (const item of result.failures)
    stderr.write(`${item.job}: ${item.result}: ${item.reason}\n`)
}

const invoked = process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href
if (invoked) {
  let needs
  try {
    needs = JSON.parse(process.env.NEEDS ?? "")
  } catch {
    needs = null
  }
  const result = evaluateChecks(needs)
  report(result, process.stdout, process.stderr)
  if (!result.ok) process.exitCode = 1
}
