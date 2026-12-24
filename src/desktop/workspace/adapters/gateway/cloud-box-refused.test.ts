import { describe, expect, it, vi } from "vitest"
import { CallFailed } from "@nessa/client/internal"
import { refusing } from "@nessa/client/testing"
import { cloudBoxRefusalWords, hasNoCloudBoxes } from "../../model/cloud-box"
import { namingRefusals } from "./cloud-box-refused"
import type { CloudBoxesLifecyclePort } from "./gateway-registry-adapter"

const failingWith = (error: unknown) => {
  const fails = vi.fn(async () => {
    throw error
  })
  return namingRefusals({
    ensure: fails,
    tryAgain: fails,
    list: fails,
    takeOffTheList: fails,
    wake: fails,
    state: fails,
    sleep: fails,
    delete: fails,
  } satisfies CloudBoxesLifecyclePort)
}

const box = {
  boxId: "box",
  name: "Studio",
  cloud: "boat",
  state: "running",
  mayRun: true,
  extraMachines: [],
  lostItsLabel: false,
  onAnotherAccount: false,
} as const

const everyCall = (port: CloudBoxesLifecyclePort) => [
  port.ensure("boat"),
  port.tryAgain(box),
  port.list(),
  port.takeOffTheList("box"),
  port.wake("box"),
  port.state("box"),
  port.sleep("box"),
  port.delete("box"),
]

const thrownBy = (call: Promise<unknown>) =>
  call.then(
    () => undefined,
    (error: unknown) => error,
  )

describe("spec_boxmachine_009 a refused call keeps its reason", () => {
  it("has words whichever call was refused", async () => {
    for (const call of everyCall(failingWith(refusing("cloud_box_no_funds"))))
      expect(cloudBoxRefusalWords(await thrownBy(call))).toMatch(/no money or room/)
  })

  it("says that nothing changed only when the gateway did", async () => {
    const said = async (applied: "no" | "unknown") =>
      cloudBoxRefusalWords(
        await thrownBy(
          failingWith(refusing("cloud_box_not_offered", { applied })).ensure("boat"),
        ),
      )
    expect(await said("no")).toContain("Nothing was changed.")
    expect(await said("unknown")).not.toContain("Nothing was changed.")
  })

  it("tells a Nessa without a cloud from a list that wasn't read", async () => {
    for (const code of ["cloud_not_configured", "unknown_method"]) {
      const without = failingWith(refusing(code))
      expect(hasNoCloudBoxes(await thrownBy(without.list()))).toBe(true)
    }
  })

  it("passes on a lost call and a code of something else as they are", async () => {
    for (const error of [
      new CallFailed("cloud.boxes.list", "lost", "unknown"),
      refusing("forbidden"),
    ])
      expect(await thrownBy(failingWith(error).list())).toBe(error)
  })
})
