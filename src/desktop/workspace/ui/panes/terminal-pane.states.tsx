import { flow, type Feature, type PlayContext } from "@nessalabs/lightbox"
import { desktop, keyFor, pickLayout } from "../../../lightbox/window"
import { workspaceLayouts } from "../../../model/workspace-layout"

export default {
  title: "Terminal/Panes",
  about:
    "A freshly opened terminal: its prompt and cursor on the first row, clear of the pane's header and its details and end buttons, in a pane and in a project's tab.",
} satisfies Feature

const terminal = '.workspace-terminal-pane [data-slot="terminal"]'

async function opened({ key, find, hover }: PlayContext): Promise<void> {
  await key(keyFor("newTerminal"))
  await find({ text: /~\/nessa %/, among: terminal })
  await hover(".workspace-terminal-pane")
}

export const TerminalPane = flow(
  desktop(),
  { "Terminal pane": opened },
  { widths: [1280, 760] },
)

const issues =
  workspaceLayouts.find((layout) => layout.id === "issues")?.label ?? "Issues"

export const TerminalTab = flow(
  desktop(),
  {
    "Issues layout": (context) => pickLayout(context, issues),
    "Project page": async ({ press, find }) => {
      await press(/^desktop-app/)
      await find(".project-page")
    },
    "Terminal tab": opened,
  },
  { widths: [1280, 760] },
)
