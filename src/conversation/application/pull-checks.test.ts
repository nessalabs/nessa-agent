import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { pullFreshMs, type PullFacts, type PullRead } from "../model/pull-checks"
import { createPullChecks, pullsKept, type PullPlace } from "./pull-checks"

const pull = { repository: "nessalabs/nessa-agent", number: 12 }
const { moving, settled, retry } = pullFreshMs

const read = (given: Partial<PullFacts> = {}): PullRead => ({
  kind: "read",
  pull: {
    title: "Fix",
    state: "open",
    checks: "pending",
    runs: [{ name: "Lint", status: "pending" }],
    everyCheckTold: true,
    ...given,
  },
})
const merged = read({ state: "merged" })
const passed = read({
  checks: "pass",
  runs: [{ name: "Lint", status: "pass" }],
})

beforeEach(() => void vi.useFakeTimers())
afterEach(() => {
  vi.useRealTimers()
  vi.restoreAllMocks()
})

function reader(gateway = "here") {
  const answers: {
    resolve: (read: PullRead) => void
    reject: (cause: Error) => void
  }[] = []
  const place: PullPlace = {
    gateway,
    read: () =>
      new Promise((resolve, reject) => {
        answers.push({ resolve, reject })
      }),
  }
  const start = Date.now()
  const checks = createPullChecks({
    elapsed: () => Date.now() - start,
    after: (ms, run) => {
      const timer = setTimeout(run, ms)
      return () => clearTimeout(timer)
    },
  })
  const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms)
  const answer = async (said: PullRead) => {
    answers.at(-1)?.resolve(said)
    await pass(0)
  }
  return { answers, place, checks, pass, answer, said: () => checks.said(place, pull) }
}

it("starts reads only while a card is seen, one at a time (CHATVIEW-031)", async () => {
  const { answers, place, checks, pass, answer, said } = reader()
  await pass(settled)
  expect(answers).toHaveLength(0)
  const leave = checks.see(place, pull)
  const leaveOther = checks.see(place, { ...pull, repository: "NessaLabs/nessa-agent" })
  await pass(settled * 3)
  expect(answers).toHaveLength(1)
  await answer(read())
  expect(said()).toEqual(read())
  await pass(0)
  expect(answers).toHaveLength(2)
  await answer(read())
  await pass(moving - 1)
  expect(answers).toHaveLength(2)
  await pass(1)
  expect(answers).toHaveLength(3)
  await answer(passed)
  leave()
  leave()
  await pass(settled)
  expect(answers).toHaveLength(4)
  leaveOther()
  await answer(passed)
  await pass(settled * 5)
  expect(answers).toHaveLength(4)
})

it("joins the read that is out when the card comes back (CHATVIEW-031)", async () => {
  const { answers, place, checks, pass, answer, said } = reader()
  const leave = checks.see(place, pull)
  await pass(0)
  leave()
  checks.see(place, pull)
  await pass(moving)
  expect(answers).toHaveLength(1)
  await answer(passed)
  expect(said()).toEqual(passed)
})

it("coming back does not shorten the wait (CHATVIEW-031)", async () => {
  const { answers, place, checks, pass, answer } = reader()
  const leave = checks.see(place, pull)
  await pass(0)
  await answer(passed)
  leave()
  await pass(settled / 2)
  checks.see(place, pull)()
  checks.see(place, pull)
  await pass(settled / 2 - 1)
  expect(answers).toHaveLength(1)
  await pass(1)
  expect(answers).toHaveLength(2)
})

it("reads a merged pull request again only when it is seen again (CHATVIEW-031)", async () => {
  const { answers, place, checks, pass, answer, said } = reader()
  const leave = checks.see(place, pull)
  await pass(0)
  await answer(merged)
  await pass(settled * 10)
  expect(answers).toHaveLength(1)
  leave()
  checks.see(place, pull)
  await pass(0)
  expect(answers).toHaveLength(2)
  expect(said()).toEqual(merged)
})

it("keeps what was read when a later read is lost, and tries again soon (CHATVIEW-031)", async () => {
  vi.spyOn(console, "warn").mockImplementation(() => undefined)
  const { answers, place, checks, pass, answer, said } = reader()
  const slow = 30_000
  const lose = async () => {
    await pass(slow)
    answers.at(-1)?.reject(new Error("closed"))
    await pass(0)
  }
  checks.see(place, pull)
  await pass(0)
  let asked = 1
  for (const wait of [retry, retry * 2, retry * 4, retry * 8, settled, settled]) {
    await lose()
    expect(said()).toBeUndefined()
    await pass(wait - 1)
    expect(answers).toHaveLength(asked)
    await pass(1)
    expect(answers).toHaveLength(++asked)
  }
  await answer(passed)
  await pass(settled)
  await lose()
  expect(said()).toEqual(passed)
  await pass(retry)
  await answer({ kind: "trouble", why: "unreachable" })
  expect(said()).toEqual(passed)
  await pass(settled)
  await answer({ kind: "trouble", why: "signedOut" })
  expect(said()).toEqual({ kind: "trouble", why: "signedOut" })
  await pass(settled)
  await answer(passed)
  expect(said()).toEqual(passed)
})

it("shows nothing that another sign-in read (CHATVIEW-031)", async () => {
  const { answers, place, checks, pass, answer, said } = reader()
  checks.signedInAs("here", 1)
  checks.see(place, pull)
  await pass(0)
  await answer(passed)
  checks.signedInAs("here", 1)
  checks.signedInAs("elsewhere", 2)
  expect(said()).toEqual(passed)
  checks.signedInAs("here", 2)
  expect(said()).toBeUndefined()
  await pass(0)
  expect(answers).toHaveLength(2)
  checks.signedInAs("here", null)
  await pass(settled)
  expect(answers).toHaveLength(2)
  await answer(passed)
  expect(said()).toBeUndefined()
  expect(answers).toHaveLength(3)
})

it("does not ask again where the person may not read (CHATVIEW-032)", async () => {
  const { answers, place, checks, pass, answer } = reader()
  checks.see(place, pull)
  await pass(0)
  await answer({ kind: "notTheirs" })
  await pass(settled * 10)
  expect(answers).toHaveLength(1)
})

it("forgets the pull requests seen longest ago, but none on screen", async () => {
  const { place, checks, pass, said, answer } = reader()
  checks.see(place, pull)
  await pass(0)
  await answer(passed)
  const first = { ...pull, number: 1000 }
  const leave = checks.see(place, first)
  await pass(0)
  await answer(passed)
  leave()
  for (let number = 1; number <= pullsKept; number += 1)
    checks.see(place, { ...pull, number: 2000 + number })()
  expect(said()).toEqual(passed)
  expect(checks.said(place, first)).toBeUndefined()
})
