// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, it } from "vitest"
import { closedSheet, sheetReducer, type ToolLine } from "../model/setup-sheet"
import { SetupSheet } from "./setup-sheet"

let root: Root | undefined

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

afterEach(() => {
  act(() => root?.unmount())
  root = undefined
  document.body.replaceChildren()
})

it("spec_plugin_004 shows every critical permission in a card of its own", () => {
  const state = sheetReducer(closedSheet, {
    type: "open",
    seq: 1,
    appId: "notes",
    digest: "d".repeat(64),
    capabilities: ["sessions.read", "sessions.read.everywhere", "issues.read.everywhere"],
    desktop: ["localCode"],
    place: undefined,
    trust: "local",
    tools: [],
  })
  const host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
  act(() => root?.render(<SetupSheet state={state} dispatch={() => {}} />))
  const cards = [
    ...document.querySelectorAll('.ask-cards-critical [data-slot="settings-group-card"]'),
  ]
  expect(cards).toHaveLength(3)
  for (const card of cards) {
    expect(card.querySelectorAll("[data-setup-critical]")).toHaveLength(1)
  }
})

it("[LENT-001|test|shown-in-the-review] says what each tool does, however many there are", () => {
  const shows = (tools: readonly ToolLine[]) => {
    act(() => root?.unmount())
    document.body.replaceChildren()
    const host = document.createElement("div")
    document.body.append(host)
    root = createRoot(host)
    const state = sheetReducer(closedSheet, {
      type: "open",
      seq: 1,
      appId: "phones",
      digest: "d".repeat(64),
      capabilities: [],
      desktop: [],
      place: undefined,
      trust: "local",
      tools,
    })
    act(() => root?.render(<SetupSheet state={state} dispatch={() => {}} />))
    return [...document.querySelectorAll("[data-setup-tool]")].map(
      (row) => row.textContent ?? "",
    )
  }
  expect(shows([])).toEqual([])
  const one = shows([{ name: "tap", description: "Tap the screen", everywhere: false }])
  expect(one).toHaveLength(1)
  expect(one[0]).toContain("Tap the screen")
  const names = ["tap", "type", "home", "swipe", "shake", "lock"]
  const many = shows(
    names.map((name) => ({ name, description: `Do ${name}`, everywhere: true })),
  )
  expect(many).toHaveLength(names.length)
  for (const [at, name] of names.entries()) expect(many[at]).toContain(`Do ${name}`)
  expect(document.body.textContent).toContain("Every chat’s agent can")
  expect(document.body.textContent).not.toContain("A chat’s agent can")
})
