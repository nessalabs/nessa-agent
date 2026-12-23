import { CloudBoxErrorCode } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import {
  cloudBoxActions,
  cloudBoxNote,
  cloudBoxRefusalIsFinal,
  cloudBoxRefusalWords,
  connectedBoxDetail,
  recordedStateOf,
  type CloudBox,
  type CloudBoxState,
} from "./cloud-box"

const box: CloudBox = {
  boxId: "11111111-2222-3333-4444-555555555555",
  name: "Studio",
  cloud: "boat",
  machine: "vm-1",
  state: "running",
  mayRun: true,
  extraMachines: [],
  lostItsLabel: false,
  onAnotherAccount: false,
}

const states: readonly CloudBoxState[] = [
  "asking",
  "setting_up",
  "running",
  "stopping",
  "sleeping",
  "refused",
  "removing",
  "failed",
]

const costs = /cost(s)? money/

describe("spec_boxmachine_007 what a box's row says", () => {
  it("says of every box that may run and isn't in use that it may cost money", () => {
    for (const state of states) {
      if (state === "running" || state === "sleeping" || state === "failed") continue
      for (const refusedFor of ["another_machine", "not_as_agreed"] as const) {
        const said = cloudBoxNote({ ...box, state, refusedFor }, "Boat")
        expect(said, state).toMatch(costs)
      }
    }
  })

  it("says nothing of a box that works", () => {
    expect(cloudBoxNote(box, "Boat")).toBeUndefined()
    expect(
      cloudBoxNote({ ...box, state: "sleeping", mayRun: false }, "Boat"),
    ).toBeUndefined()
  })

  it("doesn't say that a machine at rest runs", () => {
    const said = cloudBoxNote(
      { ...box, state: "refused", refusedFor: "not_as_agreed", mayRun: false },
      "Boat",
    )
    expect(said).not.toMatch(/still run/)
    expect(said).toContain("may hold your work")
  })

  it("says of a refused machine without its label only what the person can do", () => {
    const said = cloudBoxNote(
      { ...box, state: "refused", refusedFor: "lost_its_label", lostItsLabel: true },
      "Boat",
    )
    expect(said).toContain("Delete it on Boat’s site")
    expect(said).toMatch(costs)
    expect(said).not.toContain("no longer has its machine")
  })

  it("names every extra machine, also on a box that works", () => {
    const said = cloudBoxNote({ ...box, extraMachines: ["vm-2", "vm-3"] }, "Boat")
    expect(said).toContain("vm-2, vm-3")
    expect(said).toMatch(costs)
  })

  it("says that Nessa can't delete a machine that lost its label", () => {
    const lost = { ...box, state: "removing" as const, lostItsLabel: true }
    expect(cloudBoxNote(lost, "Boat")).toContain("vm-1")
    expect(cloudBoxActions(lost)).toEqual([])
  })
})

describe("what can be done about a box", () => {
  it("only takes a box of an account that isn't connected off the list", () => {
    for (const state of states)
      expect(cloudBoxActions({ ...box, state, onAnotherAccount: true })).toEqual([
        "takeOff",
      ])
  })

  it("offers to go on or to delete it in every other state but removing", () => {
    for (const state of states) {
      const actions = cloudBoxActions({ ...box, state })
      if (state === "removing") expect(actions).toEqual([])
      else expect(actions).toContain("delete")
    }
  })

  it("reads a box being removed as gone for its connection", () => {
    expect(recordedStateOf("removing")).toBe("deleted")
    expect(recordedStateOf("asking")).toBe("provisioning")
    expect(recordedStateOf("stopping")).toBe("sleeping")
  })
})

describe("spec_boxmachine_009 the words for a refusal", () => {
  const generic = new Set<string>([
    CloudBoxErrorCode.InvalidRequest,
    CloudBoxErrorCode.CloudBoxAlreadyExists,
  ])

  it("has words for every code a person can meet", () => {
    for (const refusal of Object.values(CloudBoxErrorCode))
      expect(cloudBoxRefusalWords({ refusal }) !== undefined, refusal).toBe(
        !generic.has(refusal),
      )
  })

  it("says that nothing was changed only when the gateway did", () => {
    const refusal = CloudBoxErrorCode.CloudBoxNotOffered
    expect(cloudBoxRefusalWords({ refusal, changedNothing: true })).toContain(
      "Nothing was changed",
    )
    for (const code of Object.values(CloudBoxErrorCode))
      expect(cloudBoxRefusalWords({ refusal: code }) ?? "").not.toMatch(/nothing/i)
  })

  it("says once that a machine may exist, and what it may cost", () => {
    const asking = cloudBoxNote({ ...box, state: "asking" }, "Boat")
    const failure = cloudBoxRefusalWords({
      refusal: CloudBoxErrorCode.CloudBoxNoClearAnswer,
    })
    expect(failure).toContain("cost money")
    expect(connectedBoxDetail(failure, asking)).toBe(failure)
    expect(connectedBoxDetail("Offline.", asking)).toBe(`Offline. ${asking}`)
    for (const state of states)
      for (const onAnotherAccount of [false, true]) {
        const said = connectedBoxDetail(
          failure,
          cloudBoxNote({ ...box, state, onAnotherAccount, mayRun: true }, "Boat"),
        )
        expect(said.match(/cost money/g), state).toHaveLength(1)
      }
  })

  it("has no words for what isn't a refusal", () => {
    expect(cloudBoxRefusalWords(new Error("socket closed"))).toBeUndefined()
    expect(cloudBoxRefusalWords({ refusal: "toString" })).toBeUndefined()
    expect(cloudBoxRefusalIsFinal(new Error("socket closed"))).toBe(false)
  })

  it("asks again by itself only while a machine is being set up", () => {
    expect(
      Object.values(CloudBoxErrorCode).filter(
        (refusal) => !cloudBoxRefusalIsFinal({ refusal }),
      ),
    ).toEqual([
      "cloud_box_not_running",
      "cloud_box_still_being_set_up",
      "cloud_box_bootstrap_failed",
    ])
  })
})
