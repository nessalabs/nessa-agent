import { flow, matrix, type Feature, type PlayContext } from "@nessalabs/lightbox"
import { desktop, pickLayout } from "../lightbox/window"
import { workspaceLayouts, type WorkspaceLayoutId } from "../model/workspace-layout"

const workspaceLayout = (id: WorkspaceLayoutId) =>
  workspaceLayouts.find((layout) => layout.id === id)?.label ?? id

export default {
  title: "Issues/Issues layout",
  about:
    "The Issues layout on the sample projects: board, places, one issue, new task and new project.",
  widths: [1280],
} satisfies Feature

const issues = (context: PlayContext) => pickLayout(context, workspaceLayout("issues"))

const views: Record<string, (context: PlayContext) => Promise<void>> = {
  Board: async () => {},
  Backlog: ({ press }) => press(/^Backlog/),
  Done: ({ press }) => press(/^Done/),
  All: ({ press }) => press(/^All/),
  "Needs you": ({ press }) => press(/^Needs you/),
  "Every task": ({ press }) => press(/^Tasks/),
  "Another project": ({ press }) => press(/^gateway, /),
  "Project with no issues": ({ press }) => press(/^sdk$/),
}

export const Places = matrix({ place: Object.keys(views) }, desktop(), {
  play: async (context, { place }) => {
    await issues(context)
    await views[place](context)
  },
})

export const OpenAnIssue = flow(desktop(), {
  "Issues layout": issues,
  "Opened an issue": async ({ press, find }) => {
    await press(/Cap how many panes a window splits into/)
    await find({ text: /Cap how many panes/, among: "h1, h2" })
  },
})

export const NewTask = flow(desktop(), {
  "Issues layout": issues,
  "New task open": ({ press }) => press("New task"),
})

export const NewProject = flow(desktop(), {
  "Issues layout": issues,
  "New project open": ({ press }) => press("New project"),
})
