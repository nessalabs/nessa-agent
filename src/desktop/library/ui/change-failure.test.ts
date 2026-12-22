import { expect, it } from "vitest"
import { CloudRefused } from "../../cloud/model/refusal"
import { heldReducer, heldView, nothingHeld } from "../../cloud/model/held"
import { readFailure } from "./change-failure"

const again = (error: unknown) => {
  let held = nothingHeld<number, never>()
  held = heldReducer(held, { type: "ask" })
  held = heldReducer(held, { type: "answer", seq: 1, value: 1 })
  held = heldReducer(held, { type: "ask" })
  held = heldReducer(held, { type: "fail", seq: 2, error })
  return readFailure(heldView(held, () => {}).read)
}

it("[LIBACT-006|test|failed-again] says that a later read failed though an older answer is kept", () => {
  expect(again(new CloudRefused({ kind: "offline" }))).toBe("failed")
  expect(again(new CloudRefused({ kind: "not_available" }))).toBe("absent")
  expect(readFailure({ kind: "read", value: 1 })).toBeUndefined()
  expect(readFailure({ kind: "reading" })).toBeUndefined()
})
