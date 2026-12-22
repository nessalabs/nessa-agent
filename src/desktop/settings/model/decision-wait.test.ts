import { expect, it } from "vitest"
import { autoPickWords } from "./decision-wait"
import { waitOptions } from "./decision-wait-choice"

it("[DHLP-013|model|says-who-settles-easy-choices] names the helper only while it screens, and the wait behind it when it does not", () => {
  const words = (easyChoices: "you" | "wait" | "helper", screen: boolean) =>
    autoPickWords({ easyChoices, easyAfterSeconds: 7200, screen })
  expect(words("you", true)).toBe("Auto-pick off")
  expect(words("wait", true)).toBe("Auto-pick after 2 hours")
  expect(words("helper", true)).toBe("Helper answers easy choices")
  expect(words("helper", false)).toBe("Auto-pick after 2 hours")
})

it("[DHLP-013|model|one-easy-choice-setting] a wait typed in Settings stays among the waits a project offers", () => {
  const labels = (current: number) => waitOptions(current).map((each) => each.label)
  expect(labels(300)).toEqual(labels(60))
  expect(labels(720)).toContain("12 minutes")
  expect(labels(720).indexOf("12 minutes")).toBe(labels(720).indexOf("15 minutes") - 1)
})
