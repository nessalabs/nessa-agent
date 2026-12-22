import { expect, it } from "vitest"
import { autoPickWords } from "./decision-wait"

it("[DHLP-013|model|says-who-settles-easy-choices] names the helper only while it screens, and the wait behind it when it does not", () => {
  const words = (easyChoices: "you" | "wait" | "helper", screen: boolean) =>
    autoPickWords({ easyChoices, easyAfterSeconds: 7200, screen })
  expect(words("you", true)).toBe("Auto-pick off")
  expect(words("wait", true)).toBe("Auto-pick after 2 hours")
  expect(words("helper", true)).toBe("Helper answers easy choices")
  expect(words("helper", false)).toBe("Auto-pick after 2 hours")
})
