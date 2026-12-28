import { expect, it } from "vitest"
import { setupOf } from "./setup-steps"

const presses = (setup: ReturnType<typeof setupOf>) =>
  setup.steps.flatMap(({ press }) => (press ? [press.says] : []))

it("[SIMVIEW-002|test|each-missing-part] every missing part has its own title and at most one thing to press", () => {
  const parts = [
    ["mac", []],
    ["silicon", []],
    ["macos", []],
    ["xcode", ["Get Xcode"]],
    ["xcode_opened", []],
    ["system", ["Download"]],
    ["node", ["Get Node.js"]],
  ] as const
  for (const [missing, says] of parts) {
    const setup = setupOf(missing)
    expect(setup.title).not.toBe("")
    expect(presses(setup)).toEqual(says)
  }
})

it("[SIMVIEW-003|test|download-failed] says how far a download is, why it stopped, and when space is short", () => {
  const moving = setupOf("system", { part: "system", percent: 37 })
  expect(moving.steps[1]).toMatchObject({ note: "37%", percent: 37, state: "moving" })
  expect(presses(moving)).toEqual(["Cancel"])
  const failed = setupOf("system", { part: "system", failed: "No network" })
  expect(failed.note).toBe("No network")
  expect(presses(failed)).toEqual(["Try again"])
  expect(setupOf("system", undefined, 6_200).steps[1]?.note).toBe(
    "About 10 GB, 6 GB free",
  )
})
