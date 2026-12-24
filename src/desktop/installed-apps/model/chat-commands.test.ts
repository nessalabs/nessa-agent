import { describe, expect, it } from "vitest"
import { chatCommandGroups, type DeclaredCommand } from "./chat-commands"
import type { DeclaredView } from "./app-views"

const aside: DeclaredView = {
  id: "aside",
  title: "Side chat",
  places: ["pane"],
  opens: "beside",
}
const home: DeclaredView = {
  id: "home",
  title: "Semester",
  places: ["sidebar"],
  opens: "here",
}
const command = (id: string, view = "aside"): DeclaredCommand => ({
  id,
  title: `Do ${id}`,
  on: ["session"],
  view,
})

describe("the commands plugins add to a chat", () => {
  it("[PLUGCMD-002|unit|menu-lists-commands] groups them under each plugin in the order its manifest names them", () => {
    expect(
      chatCommandGroups([
        {
          pluginId: "semester-notes",
          views: [aside],
          commands: [command("b"), command("a")],
        },
        { pluginId: "quiet", views: [aside], commands: [] },
      ]),
    ).toEqual([
      {
        appId: "semester-notes",
        appName: "Semester notes",
        commands: ["b", "a"].map((id) => ({
          id,
          title: `Do ${id}`,
          view: { appId: "semester-notes", view: "aside" },
          opens: "beside",
        })),
      },
    ])
  })

  it("leaves out one whose page a pane cannot show", () => {
    expect(
      chatCommandGroups([
        {
          pluginId: "notes",
          views: [aside, home],
          commands: [command("b", "home"), command("c", "gone")],
        },
      ]),
    ).toEqual([])
  })
})
