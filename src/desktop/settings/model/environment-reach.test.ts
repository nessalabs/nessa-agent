import { describe, expect, it } from "vitest"
import {
  allEnvironments,
  environmentPick,
  environmentReach,
  type Environment,
  type EnvironmentChoice,
  type EnvironmentReach,
} from "./environment-reach"
import { settingsCategories } from "./settings-catalogue"

const environments: readonly Environment[] = [
  { id: "local", name: "This Mac", online: true, keepsPeople: true },
  { id: "box", name: "Cloud box", online: true, keepsPeople: false },
  { id: "org", name: "Acme", online: false, keepsPeople: true },
]

const subsets = Array.from({ length: 2 ** environments.length }, (_, bits) =>
  environments.filter((_, at) => bits & (1 << at)),
)
const choices: readonly EnvironmentChoice[] = [
  allEnvironments,
  ...["local", "box", "org", "gone"].map((id) => ({ kind: "one" as const, id })),
]
const reaches: readonly EnvironmentReach[] = ["every", "one", "workspace", "window"]

describe("environmentPick", () => {
  it("[SETENV-001|property] offers what the page can change, and shows one that is listed", () => {
    for (const reach of reaches)
      for (const listed of subsets)
        for (const choice of choices)
          for (const startsOn of ["local", "org", "gone"]) {
            const pick = environmentPick(reach, listed, choice, startsOn)
            const able = listed.filter(
              (each) => reach !== "window" && (reach !== "workspace" || each.keepsPeople),
            )
            expect(pick !== undefined).toBe(able.length >= 2)
            if (!pick) continue
            expect(pick.options).toEqual(able)
            expect(pick.offersAll).toBe(reach === "every")
            const { shown } = pick
            if (shown.kind === "all") expect(pick.offersAll).toBe(true)
            else expect(able.some((each) => each.id === shown.id)).toBe(true)
            if (choice.kind === "one" && able.some((each) => each.id === choice.id))
              expect(shown).toEqual(choice)
            else if (reach === "every") expect(shown).toEqual(allEnvironments)
            else if (able.some((each) => each.id === startsOn))
              expect(shown).toEqual({ kind: "one", id: startsOn })
          }
  })

  it("offers all environments only on Chat", () => {
    expect(
      settingsCategories
        .map((each) => each.id)
        .filter((id) => environmentReach(id) === "every"),
    ).toEqual(["chat"])
  })
})
