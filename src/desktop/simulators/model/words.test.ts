import { expect, it } from "vitest"
import { pictureNote } from "./words"

it("[SIMVIEW-006|test|words] says that a picture stopped, not that the first one is on its way", () => {
  const note = (is: Parameters<typeof pictureNote>[0]["is"], failures = 0) =>
    pictureNote({ round: 0, failures, is })
  expect(note("opening")).toBeUndefined()
  expect(note("shown", 1)).toBeUndefined()
  expect(note("opening", 1)).toBe("The picture stopped. Reconnecting")
  expect(note("waiting", 1)).toBe("The picture stopped. Reconnecting")
  expect(note("lost", 3)).toBe("Couldn’t reconnect")
  expect(note("denied")).toBe("You can’t see this phone")
})
