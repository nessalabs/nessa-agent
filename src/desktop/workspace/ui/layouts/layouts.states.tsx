import { matrix, type Feature } from "@nessalabs/lightbox"
import { desktop, pickLayout } from "../../../lightbox/window"
import { workspaceLayouts } from "../../../model/workspace-layout"

export default {
  title: "Window/Layouts",
  about: "The window in each workspace layout, chosen in Settings › Workspace › Layout.",
  widths: [1280],
} satisfies Feature

export const EveryLayout = matrix(
  { layout: workspaceLayouts.map((layout) => layout.label) },
  desktop(),
  {
    play: (context, { layout }) => pickLayout(context, layout),
  },
)
