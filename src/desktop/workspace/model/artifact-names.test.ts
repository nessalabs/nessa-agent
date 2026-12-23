import { expect, it } from "vitest"
import { artifactNamed, artifactNameParts } from "./artifacts"

it("[LIBACT-012|test|names-that-fit] a new name keeps the ending, and one that no file can have is not offered", () => {
  expect(artifactNameParts("plan.md")).toEqual({ stem: "plan", extension: ".md" })
  expect(artifactNameParts("sales.dashboard.json")).toEqual({
    stem: "sales",
    extension: ".dashboard.json",
  })
  expect(artifactNameParts("Makefile")).toEqual({ stem: "Makefile", extension: "" })
  expect(artifactNameParts(".env")).toEqual({ stem: ".env", extension: "" })
  expect(artifactNamed("  Trip 2027 ", ".md", 255)).toBe("Trip 2027.md")
  for (const typed of ["", "  ", "a/b", "a\nb", "é".repeat(127)])
    expect(artifactNamed(typed, ".md", 255)).toBeUndefined()
  expect(artifactNamed("é".repeat(126), ".md", 255)).toBeDefined()
})
