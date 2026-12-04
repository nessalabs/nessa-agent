import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

import { didFullWork, mainRunPlan } from "./ci-main-run.mjs"

const MINUTE = 60 * 1000
const WINDOW = 60 * MINUTE

test("main's tip always runs in full", () => {
  assert.equal(
    mainRunPlan({ sha: "b", newest: "b", lastFullStartMs: 0, nowMs: 1, windowMs: WINDOW })
      .plan,
    "full",
  )
})

test("a replaced commit skips only while a full main run started within the window", () => {
  const replaced = (lastFullStartMs) =>
    mainRunPlan({
      sha: "a",
      newest: "b",
      lastFullStartMs,
      nowMs: 2 * WINDOW,
      windowMs: WINDOW,
    }).plan
  assert.equal(replaced(2 * WINDOW - MINUTE), "superseded")
  assert.equal(replaced(WINDOW), "superseded")
  assert.equal(replaced(WINDOW - 1), "full")
  assert.equal(replaced(null), "full")
})

test("a run did full work when its gateway-contract job was not skipped", () => {
  assert.equal(didFullWork([{ name: "gateway-contract", conclusion: "skipped" }]), false)
  assert.equal(didFullWork([{ name: "gateway-contract", conclusion: null }]), true)
  assert.equal(didFullWork([{ name: "gateway-contract", conclusion: "failure" }]), true)
  assert.equal(didFullWork([{ name: "frontend", conclusion: "success" }]), false)
})

function play(pushes, delays, windowMs) {
  const runs = pushes
    .map((at, index) => ({
      index,
      sha: `c${index}`,
      pushed: at,
      start: at + delays[index],
    }))
    .sort((a, b) => a.start - b.start || a.index - b.index)
  const full = []
  for (const run of runs) {
    const newest = pushes.findLastIndex((at) => at <= run.start)
    const lastFullStartMs = full.length
      ? Math.max(...full.map((each) => each.start))
      : null
    run.plan = mainRunPlan({
      sha: run.sha,
      newest: `c${newest}`,
      lastFullStartMs,
      nowMs: run.start,
      windowMs,
    }).plan
    if (run.plan === "full") full.push(run)
  }
  return { runs, full }
}

function* schedules() {
  const gaps = [5, 30, 90].map((each) => each * MINUTE)
  const delays = [0, 20, 70, 150].map((each) => each * MINUTE)
  for (let count = 1; count <= 4; count += 1) {
    const gapChoices = cartesian(Array(count - 1).fill(gaps))
    const delayChoices = cartesian(Array(count).fill(delays))
    for (const gapList of gapChoices) {
      const pushes = [0]
      for (const gap of gapList) pushes.push(pushes.at(-1) + gap)
      for (const delayList of delayChoices) yield { pushes, delays: delayList }
    }
  }
}

function cartesian(lists) {
  return lists.reduce(
    (all, list) => all.flatMap((prefix) => list.map((each) => [...prefix, each])),
    [[]],
  )
}

function broken({ runs, full }, windowMs) {
  for (const run of runs) {
    const tip = runs.every(
      (other) => other.pushed <= run.pushed || other.pushed > run.start,
    )
    if (tip && run.plan !== "full")
      return `${run.sha} was main's tip when it started and skipped`
    if (
      !full.some((each) => each.start <= run.start && run.start - each.start <= windowMs)
    )
      return `${run.sha} started with no full main run in the window before it`
  }
  for (const run of runs)
    if (!full.some((each) => each.index >= run.index))
      return `${run.sha} is never checked by a full run of it or a newer commit`
  return null
}

test("every schedule keeps main's tip checked, a full run in every window, and every commit covered", () => {
  let walked = 0
  for (const schedule of schedules()) {
    walked += 1
    const failure = broken(play(schedule.pushes, schedule.delays, WINDOW), WINDOW)
    assert.equal(failure, null, `${failure} in ${JSON.stringify(schedule)}`)
  }
  assert.ok(walked > 7000, `walked ${walked} schedules`)
})

test("skipping every replaced commit, the rule before this one, leaves main unchecked for hours", () => {
  const failures = [...schedules()]
    .map((schedule) => broken(play(schedule.pushes, schedule.delays, Infinity), WINDOW))
    .filter(Boolean)
  assert.ok(
    failures.some((failure) => failure.includes("no full main run in the window")),
    "the walk must reach the starvation the window prevents",
  )
})

test("the workflow asks this rule before a main push run plans nothing", () => {
  const workflow = readFileSync(
    new URL("../.github/workflows/local-auth.yml", import.meta.url),
    "utf8",
  )
  assert.match(workflow, /\/scripts\/ci-main-run\.mjs/)
  assert.match(
    workflow,
    /plan=\$\(node scripts\/ci-main-run\.mjs\)\r?\n\s+if \[ "\$plan" = superseded \]; then\r?\n\s+: \| EVENT=superseded node scripts\/ci-plan\.mjs --github-output\r?\n\s+exit 0/,
  )
})
