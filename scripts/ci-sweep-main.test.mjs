import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

import { mainRunPlan } from "./ci-main-run.mjs"
import { GH_API_MAX_BUFFER, sweepPlan } from "./ci-sweep-main.mjs"

const MINUTE = 60 * 1000
const WINDOW = 60 * MINUTE
const SWEEP_EVERY = 15 * MINUTE

const run = (fields) => ({
  head_branch: "main",
  event: "push",
  status: "queued",
  workflow_id: 1,
  name: "Local authentication platforms",
  ...fields,
})

test("only the newest waiting main push run of each workflow survives", () => {
  const plan = sweepPlan([
    run({ id: 1, head_sha: "a", created_at: "2026-12-08T10:00:00Z" }),
    run({ id: 2, head_sha: "b", created_at: "2026-12-08T10:05:00Z", status: "pending" }),
    run({ id: 3, head_sha: "c", created_at: "2026-12-08T10:10:00Z" }),
    run({ id: 4, head_sha: "a", created_at: "2026-12-08T10:00:00Z", workflow_id: 2 }),
    run({ id: 5, head_sha: "b", created_at: "2026-12-08T10:05:00Z", workflow_id: 2 }),
  ])
  assert.deepEqual(
    plan.map((each) => [each.id, each.replacedBy]),
    [
      [1, "c"],
      [2, "c"],
      [4, "b"],
    ],
  )
})

test("started runs, other branches, schedules and pull requests are never swept", () => {
  const newest = run({ id: 9, head_sha: "z", created_at: "2026-12-08T12:00:00Z" })
  const kept = [
    run({
      id: 1,
      head_sha: "a",
      created_at: "2026-12-08T10:00:00Z",
      status: "in_progress",
    }),
    run({ id: 2, head_sha: "b", created_at: "2026-12-08T10:00:00Z", event: "schedule" }),
    run({
      id: 3,
      head_sha: "c",
      created_at: "2026-12-08T10:00:00Z",
      event: "pull_request",
    }),
    run({ id: 4, head_sha: "d", created_at: "2026-12-08T10:00:00Z", head_branch: "x" }),
    run({
      id: 5,
      head_sha: "e",
      created_at: "2026-12-08T10:00:00Z",
      status: "completed",
    }),
  ]
  assert.deepEqual(sweepPlan([...kept, newest]), [])
})

test("runs created in the same second keep the higher id", () => {
  const at = "2026-12-08T10:00:00Z"
  const plan = sweepPlan([
    run({ id: 7, head_sha: "a", created_at: at }),
    run({ id: 8, head_sha: "b", created_at: at }),
  ])
  assert.deepEqual(
    plan.map((each) => each.id),
    [7],
  )
})

function swept(pushes, delays, offset, plan) {
  const runs = pushes.map((at, index) => ({
    id: index,
    index,
    pushed: at,
    start: at + delays[index],
  }))
  const cancelled = new Set()
  const last = Math.max(...runs.map((each) => each.start))
  for (let at = offset; at <= last; at += SWEEP_EVERY) {
    const waiting = runs
      .filter((each) => each.pushed <= at && at < each.start && !cancelled.has(each.id))
      .map((each) =>
        run({
          id: each.id,
          head_sha: `c${each.index}`,
          created_at: new Date(each.pushed).toISOString(),
        }),
      )
    for (const { id } of plan(waiting)) cancelled.add(id)
  }
  return { runs, cancelled }
}

function play(pushes, delays, offset, plan = sweepPlan) {
  const { runs, cancelled } = swept(pushes, delays, offset, plan)
  const started = runs
    .filter((each) => !cancelled.has(each.id))
    .sort((a, b) => a.start - b.start || a.index - b.index)
  const full = []
  for (const each of started) {
    const newest = pushes.findLastIndex((at) => at <= each.start)
    each.plan = mainRunPlan({
      sha: `c${each.index}`,
      newest: `c${newest}`,
      lastFullStartMs: full.length ? Math.max(...full.map((one) => one.start)) : null,
      nowMs: each.start,
      windowMs: WINDOW,
    }).plan
    if (each.plan === "full") full.push(each)
  }
  return { runs, started, full, cancelled }
}

function broken({ runs, started, full, cancelled }) {
  if (!started.some((each) => each.index === runs.length - 1))
    return "the newest commit's run was cancelled"
  for (const each of started) {
    const tip = runs.every(
      (other) => other.pushed <= each.pushed || other.pushed > each.start,
    )
    if (tip && each.plan !== "full")
      return `c${each.index} was main's tip when it started and skipped`
    if (!full.some((one) => one.start <= each.start && each.start - one.start <= WINDOW))
      return `c${each.index} started with no full main run in the window before it`
  }
  for (const each of runs)
    if (!full.some((one) => one.index >= each.index))
      return `c${each.index}${cancelled.has(each.id) ? " (cancelled)" : ""} is never checked by a full run of it or a newer commit`
  return null
}

function* schedules() {
  const gaps = [5, 30, 90].map((each) => each * MINUTE)
  const delays = [0, 20, 70, 150].map((each) => each * MINUTE)
  const offsets = [0, 7 * MINUTE]
  for (let count = 1; count <= 4; count += 1) {
    const gapChoices = cartesian(Array(count - 1).fill(gaps))
    const delayChoices = cartesian(Array(count).fill(delays))
    for (const gapList of gapChoices) {
      const pushes = [0]
      for (const gap of gapList) pushes.push(pushes.at(-1) + gap)
      for (const delayList of delayChoices)
        for (const offset of offsets) yield { pushes, delays: delayList, offset }
    }
  }
}

function cartesian(lists) {
  return lists.reduce(
    (all, list) => all.flatMap((prefix) => list.map((each) => [...prefix, each])),
    [[]],
  )
}

test("with the sweep, every schedule keeps main's tip checked, a full run in every window, and every commit covered", () => {
  let walked = 0
  let cancelledAny = false
  for (const schedule of schedules()) {
    walked += 1
    const result = play(schedule.pushes, schedule.delays, schedule.offset)
    cancelledAny ||= result.cancelled.size > 0
    const failure = broken(result)
    assert.equal(failure, null, `${failure} in ${JSON.stringify(schedule)}`)
  }
  assert.ok(walked > 14000, `walked ${walked} schedules`)
  assert.ok(cancelledAny, "the walk must reach schedules where the sweep cancels runs")
})

test("sweeping the newest waiting run too, the rule this one refuses, leaves a commit unchecked", () => {
  const everyWaitingRun = (waiting) => waiting.map(({ id }) => ({ id }))
  const failures = [...schedules()]
    .map((schedule) =>
      broken(play(schedule.pushes, schedule.delays, schedule.offset, everyWaitingRun)),
    )
    .filter(Boolean)
  assert.ok(
    failures.some((failure) => failure.includes("newest commit's run was cancelled")),
    "the walk must reach the lost commit that keeping the newest run prevents",
  )
})

test("the sweep workflow runs this script on a schedule with permission to cancel runs", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/sweep-main-queue.yml", import.meta.url),
    "utf8",
  )
  assert.match(workflow, /cron: "\*\/15 \* \* \* \*"/)
  assert.match(workflow, /actions: write/)
  assert.match(workflow, /sparse-checkout: \|\r?\n\s+\/scripts\/ci-sweep-main\.mjs/)
  assert.match(workflow, /run: node scripts\/ci-sweep-main\.mjs/)
})

test("gh api calls allocate at least 32 MiB of stdout buffer", () => {
  assert.ok(
    GH_API_MAX_BUFFER >= 32 * 1024 * 1024,
    `expected at least 32 MiB buffer, got ${GH_API_MAX_BUFFER}`,
  )
})
