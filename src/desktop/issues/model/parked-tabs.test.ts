import { expect, it } from "vitest"
import { noParking, park, parkedKey, parkedOf, retitleParked } from "./parked-tabs"

it("[BROWSERMARK-009] keeps the cloud address of a parked page only while it is there", () => {
  const key = parkedKey("one", "page")
  const passing = "http://127.0.0.1:61721/"
  const held = park(noParking, "one", {
    kind: "browser",
    id: "page",
    url: passing,
    title: "Preview",
  })
  const cloud = "http://localhost:3000/"
  const known = retitleParked(held, key, passing, "Preview", undefined, cloud)
  expect(parkedOf(known, key)?.tab).toMatchObject({ url: passing, cloud })
  expect(retitleParked(known, key, passing, "Preview", undefined, cloud)).toBe(known)
  const moved = retitleParked(known, key, "https://docs.test/", "Docs")
  expect(parkedOf(moved, key)?.tab).not.toHaveProperty("cloud")
})
