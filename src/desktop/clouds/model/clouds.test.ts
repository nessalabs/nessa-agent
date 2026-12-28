import { expect, it } from "vitest"
import { cloudChoices, cloudProvider, clouds } from "./clouds"

it("lists every cloud once, in the order the pickers offer them", () => {
  expect(clouds.map((cloud) => cloud.id)).toEqual(["boat", "agent37"])
  for (const cloud of clouds) expect(cloudProvider(cloud.id)).toBe(cloud)
})

it("offers each cloud, disabling one not connected and saying so when asked", () => {
  const connected = (id: string) => id === "agent37"
  expect(cloudChoices(connected)).toEqual([
    { id: "boat", label: "Boat", disabled: true },
    { id: "agent37", label: "Agent37", disabled: false },
  ])
  expect(cloudChoices(connected, "with-state")).toEqual([
    { id: "boat", label: "Boat (not connected)", disabled: true },
    { id: "agent37", label: "Agent37", disabled: false },
  ])
})
