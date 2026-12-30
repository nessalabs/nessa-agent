import { expect, it } from "vitest"
import { heldFrom, nearestTurn, nextOrientation, type Orientation } from "./held"

it("[SIMVIEW-015|test|as-held] reads how the phone is held, and leaves out what it can't read", () => {
  const told = { turn: 90, orientation: "landscape_left", hinge: 130.5 }
  expect(heldFrom(JSON.stringify(told))).toEqual(told)
  expect(heldFrom(JSON.stringify({ turn: 0, orientation: "portrait" }))).toEqual({
    turn: 0,
    orientation: "portrait",
  })
  for (const other of [
    "",
    "null",
    "4",
    JSON.stringify({ turn: 0, orientation: "sideways" }),
    JSON.stringify({ turn: "0", orientation: "portrait" }),
  ])
    expect(heldFrom(other)).toBeUndefined()
  expect(
    heldFrom(JSON.stringify({ turn: 0, orientation: "portrait", hinge: 999 })),
  ).toEqual({ turn: 0, orientation: "portrait" })
})

it("[SIMVIEW-015|test|turns] turns the phone one way round, and never the long way back", () => {
  const seen: Orientation[] = ["portrait"]
  for (let turns = 0; turns < 4; turns += 1) seen.push(nextOrientation(seen[turns]!))
  expect(seen).toEqual([
    "portrait",
    "landscape_left",
    "portrait_upside_down",
    "landscape_right",
    "portrait",
  ])
  expect(nearestTurn(270, 0)).toBe(360)
  expect(nearestTurn(360, 90)).toBe(450)
  expect(nearestTurn(0, 270)).toBe(-90)
})
