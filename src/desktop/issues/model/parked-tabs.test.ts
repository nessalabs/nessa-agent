import { expect, it } from "vitest"
import {
  noParking,
  park,
  parkedKey,
  parkedOf,
  rehomeParked,
  retitleParked,
} from "./parked-tabs"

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

it("[SPACE-006|unit] moves a place's parked tabs into another, the shown one too", () => {
  const web = { kind: "browser", id: "web:1", url: "https://a.test", title: "A" } as const
  const tasks = { kind: "tasks", id: "tasks", page: null } as const
  const both = {
    parked: [web, tasks].map((tab) => ({
      key: parkedKey("own", tab.id),
      project: "own",
      tab,
    })),
    front: parkedKey("own", web.id),
  }
  const moved = rehomeParked(both, "own", "app", (tab) => tab.kind !== "tasks")
  expect(moved).toEqual({
    parked: [{ key: parkedKey("app", web.id), project: "app", tab: web }],
    front: parkedKey("app", web.id),
  })
  expect(rehomeParked(both, "own", "app", () => false)).toEqual(noParking)
  expect(rehomeParked(both, "other", "app", () => true)).toBe(both)
})
