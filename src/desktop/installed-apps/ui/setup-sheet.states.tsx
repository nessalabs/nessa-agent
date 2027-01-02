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
    tools: [],
  }
}

const tool = (name: string, description: string, everywhere = false) => ({
  name,
  description,
  everywhere,
})

export const LendsTools = sheet({
  ...opened(["sessions.change"], []),
  tools: [
    tool("tap", "Tap the screen of the phone beside the chat"),
    tool("screenshot", "Take a picture of the screen"),
  ],
})

export const LendsToEveryChat = sheet({
  ...opened(["messages.read.everywhere"], []),
  tools: [
    tool(
      "find-people",
      "Find a person in Contacts and text messages by part of a name, number or address, with every number they have.",
      true,
    ),
    tool(
      "list-messages",
      "Read or search iMessages and text messages. The newest ones when nothing is asked for, oldest first, in local time.",
      true,
    ),
  ],
})

export const LendsManyTools = sheet({
  ...opened(["sessions.change"], []),
  tools: [
    tool("tap", "Tap the screen"),
    tool("type", "Type into the field that is selected"),
    tool("home", "Go to the home screen"),
    tool(
      "swipe",
      "Swipe from one point of the screen to another, as fast as a finger would",
    ),
    tool("open", `Open https://example.com/${"workspaces/student/projects/".repeat(4)}`),
    tool("shake", "Shake the phone"),
  ],
})

export const SmallApp = sheet(opened(["sessions.change", "records.change"], []))

export const BigApp = sheet(
  opened(
    [
      "sessions.read",
      "sessions.change",
      "issues.change",
      "artifacts.change",
      "records.change",
      "window.change",
      "sessions.read.everywhere",
      "sessions.change.everywhere",
      "issues.change.everywhere",
      "artifacts.change.everywhere",
    ],
    ["notifications", "localCode"],
  ),
)

export const ChangesAgents = sheet(
  opened(["sessions.change", "agents.read", "agents.change.everywhere"], []),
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

export const AllowsEverything = sheet(opened(["sessions.change", "everything"], []))

export const Blocked = sheet(opened(["sessions.read", "sessions.change"], [], "blocked"))

export const UnknownAsk = sheet(opened(["sessions.read", "camera"], []))

export const UpdateAsksAgain = sheet({
  type: "openUpdate",
  seq: 1,
  appId: "student-workspace",
  digest: "e".repeat(64),
  capabilities: [
    "sessions.read",
    "sessions.change",
    "issues.change",
    "issues.read.everywhere",
  ],
  desktop: ["notifications"],
  off: ["sessions.change", "issues.read.everywhere"],
  trust: "local",
  tools: [],
})

export const UpdateGroupApart = sheet({
  type: "openUpdate",
  seq: 1,
  appId: "student-workspace",
  digest: "f".repeat(64),
  capabilities: [
    "sessions.read",
    "sessions.change",
    "issues.change",
    "artifacts.change",
    "records.change",
    "window.change",
  ],
  desktop: ["notifications"],
  off: ["sessions.change"],
  trust: "local",
  tools: [],
})
