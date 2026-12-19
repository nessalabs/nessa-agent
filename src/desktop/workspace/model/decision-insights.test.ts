import { expect, it } from "vitest"
import {
  chartTop,
  findProjects,
  helperFor,
  helperOff,
  inherits,
  percent,
  ruleState,
  type ProjectRow,
} from "./decision-insights"

const row = (name: string): ProjectRow => ({
  projectId: name,
  name,
  totals: {
    decided: 1,
    byYou: 1,
    byHelper: 0,
    against: 0,
    sentBack: 0,
    guessed: 0,
    predicted: 0,
    rules: 0,
  },
  vision: false,
})

it("[DSCR-007|test|project-filter-search] finds projects by any part of the name, with or without #", () => {
  const projects = ["payments", "release", "gateway", "desktop-app"].map(row)
  expect(findProjects(projects, "").map((each) => each.name)).toHaveLength(4)
  expect(findProjects(projects, "#pay").map((each) => each.name)).toEqual(["payments"])
  expect(findProjects(projects, "  APP ").map((each) => each.name)).toEqual([
    "desktop-app",
  ])
  expect(findProjects(projects, "zzz")).toEqual([])
})

it("[DSCR-008|test|inherited-settings] a project with no settings of its own shows the defaults as inherited", () => {
  const defaults = { ...helperOff, screen: true }
  expect(inherits({ helper: { defaults, rev: 1 } })).toBe(true)
  expect(helperFor({ helper: { defaults, rev: 1 } })).toBe(defaults)
  const own = { ...helperOff, answer: true }
  expect(inherits({ helper: { defaults, own, rev: 1 } })).toBe(false)
  expect(helperFor({ helper: { defaults, own, rev: 1 } })).toBe(own)
})

it("[DSCR-006|test|rule-basis-read-live] a rule-based assumption is current only at the revision it names", () => {
  const rules = [{ id: "r", rev: 2, text: "Keep order.", source: "" }]
  expect(ruleState(rules, { id: "r", rev: 2 })).toBe("current")
  expect(ruleState(rules, { id: "r", rev: 1 })).toBe("changed")
  expect(ruleState(rules, { id: "gone", rev: 1 })).toBe("retired")
})

it("scales the chart to a round top and gives no percent of nothing", () => {
  expect(chartTop([])).toBe(4)
  expect(chartTop([{ dayMs: 0, byYou: 3, byHelper: 3 }])).toBe(10)
  expect(chartTop([{ dayMs: 0, byYou: 21, byHelper: 0 }])).toBe(30)
  expect(percent(1, 0)).toBeUndefined()
  expect(percent(1, 3)).toBe(33)
})
