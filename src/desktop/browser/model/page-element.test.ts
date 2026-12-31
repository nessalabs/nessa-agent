import { describe, expect, it } from "vitest"
import {
  elementPassage,
  elementTitle,
  pageComponentOf,
  pickedElementOf,
} from "./page-element"

const said = {
  id: "17-1",
  x: 0.25,
  y: 1.5,
  kind: "button",
  name: "Save\nchanges",
  label: "button#save",
  selector: "#save",
  width: 120.4,
  height: 36,
  styles: "display: flex",
  html: '<button id="save">Save changes</button>',
}

describe("a picked element", () => {
  it("[PAGEPOINT-002|test|answer-read] is read field by field, on one line each and inside the page", () => {
    expect(pickedElementOf(said)).toEqual({
      mark: "17-1",
      x: 0.25,
      y: 1,
      kind: "button",
      name: "Save changes",
      label: "button#save",
      selector: "#save",
      width: 120,
      height: 36,
      styles: "display: flex",
      html: said.html,
    })
    expect(pickedElementOf({ ...said, html: "x".repeat(9_000) })?.html).toHaveLength(
      2_000,
    )
  })

  it("[PAGEPOINT-002|test|answer-read] is nothing when any field is missing or of another kind", () => {
    for (const name of Object.keys(said)) {
      expect(pickedElementOf({ ...said, [name]: undefined }), name).toBeNull()
      expect(pickedElementOf({ ...said, [name]: { a: 1 } }), name).toBeNull()
    }
    for (const value of [null, undefined, "text", 3, [], {}])
      expect(pickedElementOf(value)).toBeNull()
    expect(pickedElementOf({ ...said, id: "x".repeat(65) })).toBeNull()
    expect(pickedElementOf({ ...said, x: Number.NaN })).toBeNull()
  })

  it("[PAGEPOINT-002|test|passage-written] names itself first, then says where it is, what drew it and how it looks", () => {
    const picked = pickedElementOf(said)!
    const url = "http://localhost:3000/settings"
    const component = pageComponentOf({
      names: ["SaveButton", "SettingsForm"],
      source: "/src/settings-form.tsx:42",
    })
    expect(elementPassage(picked, component, url)).toEqual({
      quote: [
        "button “Save changes”",
        `Page: ${url}`,
        "React component: SaveButton in SettingsForm (/src/settings-form.tsx:42)",
        "Selector: #save",
        "Size: 120 × 36",
        "Styles: display: flex",
        `HTML: ${said.html}`,
      ].join("\n"),
      comment: "",
      kind: "element",
    })
    expect(elementPassage(picked, null, url).quote).not.toContain("React")
    expect(elementTitle({ ...picked, name: "" })).toBe("button#save")
  })

  it("[PAGEPOINT-002|test|answer-read] takes only names and a place for its component", () => {
    expect(pageComponentOf({ names: ["App", 3, ""], source: 4 })).toEqual({
      names: ["App"],
      source: null,
    })
    expect(pageComponentOf({ names: [], source: "/src/a.tsx" })).toEqual({
      names: [],
      source: "/src/a.tsx",
    })
    for (const value of [null, {}, { names: "App" }, { names: [], source: null }])
      expect(pageComponentOf(value)).toBeNull()
  })
})
