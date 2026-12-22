import type { Feature, State } from "@nessalabs/lightbox"
import { useReducer } from "react"
import {
  closedSheet,
  sheetReducer,
  type SheetEvent,
  type Trust,
} from "../model/setup-sheet"
import { SetupSheet } from "./setup-sheet"

export default {
  title: "Apps/Setup sheet",
  about:
    "The one sheet that sets an app up: a small app's flat list, a big app's groups with critical asks in red, a blocked app, an app asking for something unknown, and a local app's update asking again.",
  widths: [1280],
} satisfies Feature

function sheet(open: Extract<SheetEvent, { type: "open" | "openUpdate" }>): State {
  function Sheet() {
    const [state, dispatch] = useReducer(sheetReducer, sheetReducer(closedSheet, open))
    return <SetupSheet state={state} dispatch={dispatch} />
  }
  return { render: () => <Sheet /> }
}

function opened(
  capabilities: readonly string[],
  desktop: readonly string[],
  trust: Trust = "local",
): Extract<SheetEvent, { type: "open" }> {
  return {
    type: "open",
    seq: 1,
    appId: "student-workspace",
    digest: "d".repeat(64),
    capabilities,
    desktop,
    place: "sidebar",
    trust,
  }
}

export const SmallApp = sheet(opened(["list", "read", "create", "send"], []))

export const BigApp = sheet(
  opened(
    [
      "list",
      "read",
      "create",
      "send",
      "tabs",
      "issues",
      "artifacts",
      "readOthers",
      "allChats",
      "github",
    ],
    ["notifications", "localCode"],
  ),
)

export const Blocked = sheet(opened(["list", "send"], [], "blocked"))

export const UnknownAsk = sheet(opened(["list", "camera"], []))

export const UpdateAsksAgain = sheet({
  type: "openUpdate",
  seq: 1,
  appId: "student-workspace",
  digest: "e".repeat(64),
  capabilities: ["list", "read", "create", "send", "github"],
  desktop: ["notifications"],
  off: ["send"],
  trust: "local",
})
