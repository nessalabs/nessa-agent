import { CloudBoxErrorCode } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import {
  cloudBoxActions,
  cloudBoxNotes,
  cloudBoxMayBeLeft,
  cloudBoxRefusalIsFinal,
  cloudBoxRefusalWords,
  connectedBoxDetail,
  mayCost,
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

describe("spec_boxmachine_007 what a box's row says", () => {
  it("counts every box that may have a machine as one that may cost money", () => {
    for (const state of states) expect(mayCost({ ...box, state }), state).toBe(true)
    const none = { ...box, state: "failed" as const, mayRun: false }
    expect(mayCost(none)).toBe(false)
    expect(mayCost({ ...none, extraMachines: ["vm-2"] })).toBe(true)
  })

  it("says that a box that should rest may still run", () => {
    for (const state of ["refused", "removing", "stopping"] as const)
      expect(cloudBoxNotes({ ...box, state }, "Boat"), state).toContain("May still run")
  })

  it("says nothing of a box that works", () => {
    expect(cloudBoxNotes(box, "Boat")).toEqual([])
    expect(cloudBoxNotes({ ...box, state: "sleeping", mayRun: false }, "Boat")).toEqual(
      [],
    )
  })

  it("doesn't say that a machine at rest runs", () => {
    const said = cloudBoxNotes(
      { ...box, state: "refused", refusedFor: "not_as_agreed", mayRun: false },
      "Boat",
    )
    expect(said).toHaveLength(1)
    expect(said[0]).toContain("may hold your work")
  })

  it("says of a refused machine without its label only what the person can do", () => {
    const said = cloudBoxNotes(
      { ...box, state: "refused", refusedFor: "lost_its_label", lostItsLabel: true },
      "Boat",
    )
    expect(said).toEqual(["Delete vm-1 on Boat’s site"])
  })

  it("names every extra machine, also on a box that works", () => {
    const said = cloudBoxNotes({ ...box, extraMachines: ["vm-2", "vm-3"] }, "Boat")
    expect(said).toEqual(["Also has unused machines: vm-2, vm-3"])
  })

  it("says that Nessa can't delete a machine that lost its label", () => {
    const lost = { ...box, state: "removing" as const, lostItsLabel: true }
    expect(cloudBoxNotes(lost, "Boat")).toContain("Delete vm-1 on Boat’s site")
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
    CloudBoxErrorCode.BoxExists,
  ])

  it("has words for every code a person can meet", () => {
    for (const refusal of Object.values(CloudBoxErrorCode))
      expect(cloudBoxRefusalWords({ refusal }) !== undefined, refusal).toBe(
        !generic.has(refusal),
      )
  })

  it("says that nothing was changed only when the gateway did", () => {
    const refusal = CloudBoxErrorCode.BoxNotOffered
    expect(cloudBoxRefusalWords({ refusal, changedNothing: true })).toContain(
      "Nothing was changed",
    )
    for (const code of Object.values(CloudBoxErrorCode))
      expect(cloudBoxRefusalWords({ refusal: code }) ?? "").not.toMatch(/nothing/i)
  })

  it("says once that a machine may exist, and what it may cost", () => {
    const asking = cloudBoxNotes({ ...box, state: "asking" }, "Boat")
    const failure = cloudBoxRefusalWords({
      refusal: CloudBoxErrorCode.BoxNoClearAnswer,
    })
    expect(failure).toContain("cost money")
    expect(connectedBoxDetail(failure, asking)).toBe(failure)
    expect(connectedBoxDetail("Offline.", asking)).toBe(
      "Offline · Checking for a machine",
    )
    for (const state of states)
      for (const onAnotherAccount of [false, true]) {
        const said = connectedBoxDetail(
          failure,
          cloudBoxNotes({ ...box, state, onAnotherAccount, mayRun: true }, "Boat"),
        )
        expect(said.match(/cost money/g), state).toHaveLength(1)
      }
  })

  it("tells a box that was never made from one whose setup failed", () => {
    const unmade = {
      refusal: CloudBoxErrorCode.BoxNoRelease,
      changedNothing: true,
    }
    const halfMade = {
      refusal: CloudBoxErrorCode.BoxBootstrapFailed,
      changedNothing: false,
    }
    expect(cloudBoxRefusalWords(unmade)).toContain("No machine was made")
    expect(cloudBoxRefusalWords(unmade)).not.toMatch(/cost/)
    expect(cloudBoxMayBeLeft(unmade)).toBe(false)
    expect(cloudBoxRefusalWords(halfMade)).toContain("costs money")
    expect(cloudBoxMayBeLeft(halfMade)).toBe(true)
    expect(cloudBoxMayBeLeft(new Error("socket closed"))).toBe(true)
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
    ).toEqual(["box_not_running", "box_still_being_set_up", "box_bootstrap_failed"])
  })
})
