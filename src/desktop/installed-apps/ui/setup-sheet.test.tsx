// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, expect, it } from "vitest"
import { closedSheet, sheetReducer } from "../model/setup-sheet"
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
