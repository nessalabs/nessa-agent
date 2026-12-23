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

export const SmallApp = sheet(opened(["chats.change", "records.change"], []))

export const BigApp = sheet(
  opened(
    [
      "chats.read",
      "chats.change",
      "issues.change",
      "artifacts.change",
      "records.change",
      "workspace.change",
      "chats.read.everywhere",
      "chats.change.everywhere",
      "issues.change.everywhere",
      "artifacts.change.everywhere",
    ],
    ["notifications", "localCode"],
  ),
)

export const ChangesAgents = sheet(
  opened(["chats.change", "agents.read", "agents.change.everywhere"], []),
)

export const ChangesProjects = sheet(
  opened(
    [
      "projects.read",
      "projects.change",
      "projects.read.everywhere",
      "projects.change.everywhere",
    ],
    [],
  ),
)

export const AllowsEverything = sheet(opened(["chats.change", "everything"], []))

export const Blocked = sheet(opened(["chats.read", "chats.change"], [], "blocked"))

export const UnknownAsk = sheet(opened(["chats.read", "camera"], []))

export const UpdateAsksAgain = sheet({
  type: "openUpdate",
  seq: 1,
  appId: "student-workspace",
  digest: "e".repeat(64),
  capabilities: ["chats.read", "chats.change", "issues.change", "issues.read.everywhere"],
  desktop: ["notifications"],
  off: ["chats.change", "issues.read.everywhere"],
  trust: "local",
})

export const UpdateGroupApart = sheet({
  type: "openUpdate",
  seq: 1,
  appId: "student-workspace",
  digest: "f".repeat(64),
  capabilities: [
    "chats.read",
    "chats.change",
    "issues.change",
    "artifacts.change",
    "records.change",
    "workspace.change",
  ],
  desktop: ["notifications"],
  off: ["chats.change"],
  trust: "local",
})
