import type { AgentDescription } from "@nessa/client/internal"
import { describe, expect, it } from "vitest"
import type { AgentChoice } from "../../../onboarding/model/onboarding"
import {
  applied,
  catalogLaunches,
  described,
  isEnabling,
  noEnables,
  pressed,
  refused,
  seen,
} from "./catalog-enable"

const at = (gatewayEpoch: string, snapshotId: number) => ({ gatewayEpoch, snapshotId })

describe("enabling a catalog agent", () => {
  it("waits for a description at or after the snapshot the enable was applied in", () => {
    const asking = pressed(noEnables, "quokka", at("e1", 3))
    expect(isEnabling(asking, "quokka")).toBe(true)
    const waiting = applied(asking, "quokka", at("e1", 4), at("e1", 3))
    expect(isEnabling(waiting, "quokka")).toBe(true)
    expect(isEnabling(described(waiting, at("e1", 3)), "quokka")).toBe(true)
    expect(isEnabling(described(waiting, at("e1", 4)), "quokka")).toBe(false)
  })

  it("ends at once when the description already shows the applied snapshot", () => {
    const asking = pressed(noEnables, "quokka", at("e1", 3))
    expect(
      isEnabling(applied(asking, "quokka", at("e1", 4), at("e1", 5)), "quokka"),
    ).toBe(false)
  })

  it("ends on a refusal", () => {
    expect(
      isEnabling(refused(pressed(noEnables, "quokka", at("e1", 3)), "quokka"), "quokka"),
    ).toBe(false)
  })

  it("keeps waiting on a description from the process it pressed in, not another one", () => {
    const waiting = applied(
      pressed(noEnables, "quokka", at("e1", 3)),
      "quokka",
      at("e2", 1),
      at("e1", 3),
    )
    expect(isEnabling(described(waiting, at("e1", 9)), "quokka")).toBe(true)
    expect(isEnabling(described(waiting, at("e3", 1)), "quokka")).toBe(false)
    expect(seen(undefined, at("e1", 1), undefined)).toBe(false)
  })

  it("offers only standard-acp agents that carry a launch", () => {
    const choice = (description: Partial<AgentDescription>) =>
      ({
        id: description.name,
        name: description.name,
        supported: true,
        offeredAtSetup: false,
        description,
      }) as AgentChoice
    const launch = { program: "quokka", arguments: ["acp"], launchDigest: "a".repeat(64) }
    expect(
      catalogLaunches([
        choice({ name: "claude", kind: "compiled" }),
        choice({ name: "quokka", kind: "standard-acp", launch, enabled: false }),
        choice({ name: "wombat", kind: "standard-acp" }),
      ]),
    ).toEqual([{ agent: "quokka", ...launch, enabled: false }])
  })
})
