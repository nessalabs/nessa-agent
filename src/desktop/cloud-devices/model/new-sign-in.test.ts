import { expect, it } from "vitest"
import type { CloudDevice } from "../../cloud"
import { newSignIn, noSignIn, type SignIn } from "./new-sign-in"

const at = (deviceId: string, signedInAt: number): CloudDevice => ({
  deviceId,
  name: deviceId,
  kind: "computer",
  here: deviceId === "here",
  signedInAt,
})

it("[NDEV-083|test|newer-than-here] tells only of devices that signed in after this one", () => {
  const devices = [at("old", 1), at("here", 5), at("late", 9)]
  expect(newSignIn(devices, noSignIn)?.deviceId).toBe("late")
  expect(newSignIn([at("old", 1), at("here", 5)], noSignIn)).toBeUndefined()
  expect(newSignIn([at("late", 9)], noSignIn)).toBeUndefined()
  expect(newSignIn([at("here", 5), at("same", 5)], noSignIn)?.deviceId).toBe("same")
})

it("[NDEV-083|test|each-told-once] tells of each one once, the first first, whatever order they are listed in", () => {
  const late = [at("a", 6), at("b", 7), at("c", 7)]
  for (const order of [late, [...late].reverse(), [late[1], late[2], late[0]]]) {
    const told: string[] = []
    let lastSeen: SignIn = noSignIn
    for (;;) {
      const found = newSignIn([at("here", 5), ...(order as CloudDevice[])], lastSeen)
      if (!found) break
      told.push(found.deviceId)
      lastSeen = found
    }
    expect(told).toEqual(["a", "b", "c"])
  }
})
