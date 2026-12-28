import { expect, it } from "vitest"
import { pickerMachines } from "./picker-machines"

const reached = [
  { gatewayId: "box", label: "Boat", isLocal: false, cloudBox: {} },
  { gatewayId: "team", label: "Acme", isLocal: false, isOrganization: true },
  { gatewayId: "ssh", label: "Studio", isLocal: false },
  { gatewayId: "local", label: "This Mac", isLocal: true },
]

it("offers this computer first, then the person's others, and no team server", () => {
  const machines = pickerMachines(reached)
  expect(machines.map(({ name, about, cloud }) => [name, about, cloud])).toEqual([
    ["This Mac", undefined, false],
    ["Boat", "Your cloud computer", true],
    ["Studio", "Another computer of yours", false],
  ])
})

it("[APPPICK-001|unit|only-here] offers only this computer to an app that asks for one here", () => {
  expect(pickerMachines(reached, "local").map(({ name }) => name)).toEqual(["This Mac"])
})

it("[APPPICK-009|unit|its-computer] offers only the computer a project is on, and none for a team server's", () => {
  const names = (on: string) => pickerMachines(reached, on).map(({ name }) => name)
  expect(names("ssh")).toEqual(["Studio"])
  expect(names("team")).toEqual([])
  expect(names("gone")).toEqual([])
})
