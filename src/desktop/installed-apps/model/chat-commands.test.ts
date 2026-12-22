import { describe, expect, it } from "vitest"
import { chatCommandGroups } from "./chat-commands"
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
const command = (id: string, view = "aside", on = ["chat"]) => ({
  id,
  title: `Do ${id}`,
  on,
  view,
})

describe("the commands plugins add to a chat", () => {
  it("[PLUGCMD-002|unit|menu-lists-commands] groups them under each plugin in the order its manifest names them", () => {
    expect(
      chatCommandGroups([
        {
          appId: "semester-notes",
          views: [aside],
          commands: [command("b"), command("a")],
        },
        { appId: "quiet", views: [aside], commands: [] },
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

  it("leaves out one for another kind of thing, and one whose page a pane cannot show", () => {
    expect(
      chatCommandGroups([
        {
          appId: "notes",
          views: [aside, home],
          commands: [
            command("a", "aside", ["issue"]),
            command("b", "home"),
            command("c", "gone"),
          ],
        },
      ]),
    ).toEqual([])
  })
})
