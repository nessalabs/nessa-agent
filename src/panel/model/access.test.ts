import { describe, expect, it } from "vitest"
import { checkReachable } from "../../desktop/model/check-reachable"
import { PERMISSIONS } from "../../host"
import {
  accessAfter,
  accessRows,
  isAccessMissing,
  NO_ACCESS_READ,
  PANEL_ACCESS,
  type AccessEvent,
  type AccessState,
  type AccessStatuses,
} from "./access"

const read = (statuses: AccessStatuses, isChatBusy = false): AccessEvent => ({
  type: "read",
  statuses,
  isChatBusy,
})
const isAccessShown = (state: AccessState) => state.isUp
const after = (...events: readonly AccessEvent[]): AccessState =>
  events.reduce(accessAfter, NO_ACCESS_READ)
const states = (state: AccessState) =>
  accessRows(PANEL_ACCESS, state).map((row) => row.state)

const allowed: AccessStatuses = {
  "screen-recording": "granted",
  accessibility: "granted",
  microphone: "granted",
}

describe("spec PANELACCESS-001: what is allowed and what is missing", () => {
  it("names only permissions the host knows", () => {
    for (const need of PANEL_ACCESS) expect(PERMISSIONS).toContain(need.permission)
  })

  it("[PANELACCESS-001|test|allowed-and-missing] shows each one with its own state", () => {
    const state = after(read({ ...allowed, accessibility: "not-granted" }))
    expect(states(state)).toEqual(["allowed", "missing", "allowed"])
    expect(isAccessShown(state)).toBe(true)
  })

  it("[PANELACCESS-001|test|unread-is-not-missing] stays away before the first read, when all is allowed, and where it can't be read", () => {
    expect(isAccessShown(NO_ACCESS_READ)).toBe(false)
    expect(isAccessShown(after(read(allowed)))).toBe(false)
    const unknown = after(
      read({
        "screen-recording": "not-applicable",
        accessibility: "unreadable",
        microphone: "not-applicable",
      }),
    )
    expect(isAccessShown(unknown)).toBe(false)
    expect(states(unknown)).toEqual([])
  })
})

describe("spec PANELACCESS-002: not now", () => {
  const missing = read({ ...allowed, accessibility: "not-granted" })

  it("[PANELACCESS-002|test|lost-later] lets the person chat, and comes back when they ask or something else is lost", () => {
    const passed = after(missing, { type: "passed" })
    expect(isAccessShown(passed)).toBe(false)
    expect(isAccessMissing(passed)).toBe(true)
    expect(isAccessShown(accessAfter(passed, missing))).toBe(false)
    expect(isAccessShown(accessAfter(passed, { type: "asked" }))).toBe(true)
    expect(
      isAccessShown(
        accessAfter(passed, read({ ...allowed, "screen-recording": "not-granted" })),
      ),
    ).toBe(true)
  })

  it("asks again for one that was allowed and then taken back", () => {
    const state = after(missing, { type: "passed" }, read(allowed), missing)
    expect(isAccessShown(state)).toBe(true)
  })
})

describe("spec PANELACCESS-003: access that starts after reopening", () => {
  it("[PANELACCESS-003|test|reopen-to-finish] offers reopening once it was added, until it is allowed", () => {
    const added = after(read({ ...allowed, "screen-recording": "after-reopening" }))
    expect(states(added)).toEqual(["reopen", "allowed", "allowed"])
    expect(isAccessShown(added)).toBe(true)
    expect(states(accessAfter(added, read(allowed)))).toEqual([
      "allowed",
      "allowed",
      "allowed",
    ])
    expect(isAccessShown(accessAfter(added, read(allowed)))).toBe(false)
  })
})

describe("spec PANELACCESS-002: every order of events", () => {
  const every: readonly AccessStatuses[] = [
    allowed,
    { ...allowed, accessibility: "not-granted" },
    { ...allowed, "screen-recording": "not-granted" },
    { ...allowed, "screen-recording": "not-granted", accessibility: "not-granted" },
    { ...allowed, accessibility: "unreadable" },
    { ...allowed, "screen-recording": "after-reopening" },
  ]
  const events: readonly AccessEvent[] = [
    ...every.map((statuses) => read(statuses)),
    ...every.map((statuses) => read(statuses, true)),
    { type: "chat-busy" },
    { type: "passed" },
    { type: "asked" },
  ]

  it("[PANELACCESS-002|test|always-a-way-back] never covers the chat with nothing to allow, and always leaves a way back", () => {
    const result = checkReachable({
      initial: NO_ACCESS_READ,
      actions: events,
      step: accessAfter,
      invariants: [
        {
          name: "a view always has something to press",
          check: (state) =>
            !isAccessShown(state) || states(state).some((each) => each !== "allowed"),
        },
        {
          name: "a busy chat is never covered by a new read",
          check: (state) =>
            state.isUp ||
            every.every((statuses) => !accessAfter(state, read(statuses, true)).isUp),
        },
        {
          name: "a list put away by a busy chat stays away while it is busy",
          check: (state) => {
            const away = accessAfter(state, { type: "chat-busy" })
            return (
              !away.isUp &&
              every.every((statuses) => !accessAfter(away, read(statuses, true)).isUp)
            )
          },
        },
        {
          name: "not now always lets the person chat",
          check: (state) => !isAccessShown(accessAfter(state, { type: "passed" })),
        },
        {
          name: "asking shows it whenever something is missing",
          check: (state) =>
            isAccessShown(accessAfter(state, { type: "asked" })) ===
            isAccessMissing(state),
        },
        {
          name: "nothing allowed stays passed",
          check: (state) =>
            state.passed.every((permission) => state.statuses[permission] !== "granted"),
        },
      ],
    })
    expect(result.violation).toBeUndefined()
    expect(result.truncated).toBe(false)
    expect(result.visited).toBeGreaterThan(10)
  })
})
