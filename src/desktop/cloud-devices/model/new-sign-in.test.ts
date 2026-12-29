import { expect, it } from "vitest"
import type { CloudDevice } from "../../cloud"
import { newSignIn } from "./new-sign-in"

const at = (deviceId: string, signedInAt: number): CloudDevice => ({
  deviceId,
  name: deviceId,
  kind: "computer",
  here: deviceId === "here",
  signedInAt,
})

it("[NDEV-083|test|newer-than-here] tells only of devices that signed in after this one", () => {
  const devices = [at("old", 1), at("here", 5), at("late", 9)]
  expect(newSignIn(devices, 0)?.deviceId).toBe("late")
  expect(newSignIn([at("old", 1), at("here", 5)], 0)).toBeUndefined()
  expect(newSignIn([at("late", 9)], 0)).toBeUndefined()
})

it("[NDEV-083|test|each-told-once] tells of each one once, the first first, whatever order they are listed in", () => {
  const late = [at("a", 6), at("b", 7), at("c", 8)]
  for (const order of [late, [...late].reverse(), [late[1], late[2], late[0]]]) {
    const told: string[] = []
    let seenUntil = 0
    for (;;) {
      const found = newSignIn([at("here", 5), ...(order as CloudDevice[])], seenUntil)
      if (!found) break
      told.push(found.deviceId)
      seenUntil = found.signedInAt
    }
    expect(told).toEqual(["a", "b", "c"])
  }
})
