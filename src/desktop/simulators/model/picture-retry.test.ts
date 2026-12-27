import { expect, it } from "vitest"
import { newPicture, pictureState, waitOf, type PictureEvent } from "./picture-retry"

const lost: PictureEvent = { type: "ended", why: "lost" }

it("[SIMVIEW-006|test|gives-up] opens again after 1, 2 and 4 seconds, then only when asked", () => {
  let state = newPicture
  const waits: number[] = []
  for (let tries = 0; tries < 3; tries += 1) {
    state = pictureState(state, lost)
    waits.push(waitOf(state))
    state = pictureState(state, { type: "open" })
  }
  expect(waits).toEqual([1_000, 2_000, 4_000])
  state = pictureState(state, lost)
  expect(state.is).toBe("lost")
  expect(pictureState(state, { type: "open" })).toBe(state)
  expect(pictureState(state, { type: "again" })).toMatchObject({
    is: "opening",
    failures: 0,
  })
})

it("[SIMVIEW-006|test|opened-again] a picture that came back starts the waits over, and a refusal is final", () => {
  const back = pictureState(pictureState(newPicture, lost), { type: "open" })
  const shown = pictureState(back, { type: "drawn" })
  expect(waitOf(pictureState(shown, lost))).toBe(1_000)
  expect(pictureState(shown, { type: "ended", why: "denied" }).is).toBe("denied")
})
