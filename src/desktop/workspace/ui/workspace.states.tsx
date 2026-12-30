import { flow, matrix, type Feature, type PlayContext } from "@nessalabs/lightbox"
import { advancedMode, desktop, keyFor, openChat } from "../../lightbox/window"

export default {
  title: "Window/Workspace",
  about:
    "The desktop window on its sample workspace: what each click and shortcut opens, layer by layer.",
  widths: [1280],
} satisfies Feature

export const OpenAChat = flow(desktop(), {
  "Opened on the pinned chat": () => {},
  "Picked another chat": (context) => openChat(context, /Remove the vault passphrase/),
  "Picked a chat that needs you": (context) =>
    openChat(context, /Release build signing fails/),
})

export const ToolTrace = flow(desktop(), {
  Folded: () => {},
  "Opened the tool runs": async ({ press, find }) => {
    await press(/Ran 3 tools/)
    await find({ text: /split-view-math/ })
  },
})

const panes = (root: HTMLElement) => root.querySelectorAll(".workspace-pane").length

const morePanes =
  (command: "splitRight" | "splitDown") =>
  async ({ key, root, check, wait }: PlayContext) => {
    const before = panes(root)
    await key(keyFor(command))
    for (let waited = 0; panes(root) === before && waited < 3000; waited += 50)
      await wait(50)
    check(`${command} opens another pane`, panes(root) > before)
  }

const views = {
  "Sidebar hidden": async ({ key, find }: PlayContext) => {
    await key(keyFor("toggleSidebar"))
    await find({ text: /^Show Sidebar/ })
  },
  "Chat list hidden": async ({ key, find }: PlayContext) => {
    await key(keyFor("toggleSessionList"))
    await find({ text: /^Show Chat List/ })
  },
  "Panel shown": async ({ key, find }: PlayContext) => {
    await key(keyFor("togglePanel"))
    await find({ text: /^Hide Panel/ })
  },
  "Chat details": async ({ key, find }: PlayContext) => {
    await key(keyFor("toggleChatDetails"))
    await find({ text: /^Hide chat details/ })
  },
  "Agents overview": async ({ key, find }: PlayContext) => {
    await key(keyFor("showOverview"))
    await find(".workspace-overview-layer")
  },
  "Quick switcher": async ({ key, find }: PlayContext) => {
    await key(keyFor("switcher"))
    await find(".workspace-switcher")
  },
  "Searching chats": async ({ key, type }: PlayContext) => {
    await key(keyFor("search"))
    await type('input[placeholder="Search chats"]', "pane")
  },
  "New chat": ({ key }: PlayContext) => key(keyFor("newSession")),
  "Split right": morePanes("splitRight"),
  Places: ({ press }: PlayContext) => press("Show places"),
  "Project settings": ({ press }: PlayContext) => press("Settings for desktop-app"),
  "Pane actions": ({ press }: PlayContext) => press("Pane actions"),
  "Composer more": ({ press }: PlayContext) => press("More"),
  "Place of a new chat": async (context: PlayContext) => {
    await advancedMode(context)
    await context.press("Back to nessa Studio")
    await context.gone("#settings-panel")
    await context.key(keyFor("newSession"))
    await context.press(/^Works in/)
    await context.find('[role="menu"]')
  },
} satisfies Record<string, (context: PlayContext) => Promise<void>>

type View = keyof typeof views

export const Views = matrix({ view: Object.keys(views) as View[] }, desktop(), {
  play: (context, { view }) => views[view](context),
})

export const FourPanes = flow(desktop(), {
  "One pane": () => {},
  "Two panes": morePanes("splitRight"),
  "Three panes": morePanes("splitRight"),
  "Four panes": morePanes("splitDown"),
})

export const NarrowWindow = { render: desktop(), widths: [760] }
