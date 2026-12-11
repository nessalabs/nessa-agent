import { flow, matrix, type Feature, type PlayContext } from "@nessalabs/lightbox"
import { desktop, keyFor } from "../../../lightbox/window"

export default {
  title: "Chat details/Outputs and decisions",
  about:
    "The chat details card and what it opens: decisions, outputs, changes, and an output over the chat.",
  widths: [1280],
} satisfies Feature

const details = ({ key, find }: PlayContext) =>
  key(keyFor("toggleChatDetails")).then(() => find({ text: /^Outputs/ }).then(() => {}))

const views: Record<string, (context: PlayContext) => Promise<void>> = {
  Decisions: ({ press }) => press(/^Decisions/),
  Outputs: ({ press }) => press(/^Outputs/),
  Changes: ({ press }) => press(/added, \d+ removed/),
}

export const Views = matrix({ view: Object.keys(views) }, desktop(), {
  play: async (context, { view }) => {
    await details(context)
    await views[view](context)
  },
})

export const ChatToOutput = flow(desktop(), {
  Chat: () => {},
  "Details open": details,
  "Opened an output": ({ press }) => press(/^pane-layout-plan\.md/),
})
