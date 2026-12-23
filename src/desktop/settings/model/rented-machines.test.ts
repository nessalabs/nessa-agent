import { expect, it } from "vitest"
import { ComputeRefusalCode } from "@nessa/client"
import {
  accountWords,
  groupWords,
  overrunWarning,
  refusedWords,
  rentingCloud,
  stopWords,
  timeLeft,
} from "./rented-machines"

const lambda = rentingCloud("lambda")

it("[COMPUTE-021|test|a-refusal-says-why-in-words] says every refusal, with the reason only where it helps", () => {
  for (const refusal of Object.values(ComputeRefusalCode)) {
    const words = refusedWords(lambda, { refusal, reason: "node: not found" })
    expect(words).toMatch(/^[A-Z].*[.]$/)
    expect(words).not.toContain(refusal)
  }
  expect(
    refusedWords(lambda, { refusal: "compute_unavailable", reason: "node: not found" }),
  ).toBe("Lambda couldn’t be asked (node: not found).")
  expect(refusedWords(lambda, { refusal: "compute_unavailable" })).toBe(
    "Lambda couldn’t be asked.",
  )
  expect(refusedWords(lambda, {})).toBe("Lambda couldn’t be reached. Try again.")
  expect(
    refusedWords(lambda, { refusal: "compute_rejected", reason: "x".repeat(4000) })
      .length,
  ).toBeLessThan(200)
})

it("says a sweep that failed before anything else, and the overrun only where Nessa ends machines", () => {
  const account = { connected: true, endsMachinesItself: false }
  expect(accountWords(lambda, account)).toContain(overrunWarning)
  expect(accountWords(lambda, { ...account, sweepProblem: "down" })).toContain(
    "may still cost money",
  )
  expect(accountWords(lambda, { ...account, connected: false })).toBe("Not connected")
  expect(
    accountWords(rentingCloud("modal"), { connected: true, endsMachinesItself: true }),
  ).toBe("Connected")
})

it("[COMPUTE-023|test|time-left-is-said-in-words] says the time left and what a stop costs", () => {
  const now = 1_000_000
  const left = (seconds: number) => timeLeft(1000 + seconds, now)
  expect(left(-5)).toBe("time is up")
  expect(left(0)).toBe("time is up")
  expect(left(1)).toBe("1 min left")
  expect(left(59 * 60)).toBe("59 min left")
  expect(left(3600)).toBe("1 h left")
  expect(left(3600 + 61)).toBe("1 h 2 min left")
  expect(left(47 * 3600 + 59 * 60)).toBe("47 h 59 min left")
  expect(left(48 * 3600)).toBe("2 days left")
  const group = { group: "g", machines: 1, ready: false, endsAt: 0 }
  expect(groupWords(lambda, group, now)).toBe(
    "Lambda · 1 machine · not ready · time is up",
  )
  expect(stopWords(group)).toBe("Stop 1 machine? Everything on it is lost.")
})
