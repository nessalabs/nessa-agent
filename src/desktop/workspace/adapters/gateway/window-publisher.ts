import type {
  ClientGroups,
  WorkspacePaneItem,
  WorkspaceWidget,
  WorkspaceWindow,
} from "@nessa/client/internal"
import type { WindowPublisher } from "../../application/ports"
import { latestSender, type WatchedClient } from "./latest-sender"
import type { ShownItem, ShownPanel, ShownWindow } from "../../model/shown-window"

export interface WindowPublishClient extends WatchedClient {
  readonly window: Pick<ClientGroups["window"], "publish">
}

const conversationId = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

export function windowPublisher(options: {
  connected: () => Promise<WindowPublishClient>
  after: (ms: number, run: () => void) => () => void
  retryMs: number
  windowId?: string
}): WindowPublisher {
  const windowId = options.windowId ?? crypto.randomUUID()
  let revision = 0
  let held: number | undefined
  let waiting: Array<(revision: number) => void> = []
  const settle = () => {
    if (held === undefined || !sender.resting()) return
    const revision = held
    const settled = waiting
    waiting = []
    for (const resolve of settled) resolve(revision)
  }
  const sender = latestSender<WindowPublishClient, ShownWindow | null>({
    connected: options.connected,
    after: options.after,
    retryMs: options.retryMs,
    starting() {
      held = undefined
    },
    async send(client, window) {
      revision += 1
      const published = await client.window.publish({
        windowId,
        revision,
        ...(window ? { window: wire(window) } : {}),
      })
      held = sender.isLatest(window) ? published.revision : undefined
    },
    refused(window, error) {
      console.warn("The gateway refused what the window shows", error)
      if (window && sender.isLatest(window)) sender.put(null)
    },
    rested: settle,
  })
  return {
    windowId,
    publish(window) {
      if (!sender.isLatest(window)) held = undefined
      sender.put(window)
    },
    settled() {
      return new Promise((resolve) => {
        waiting.push(resolve)
        settle()
      })
    },
  }
}

function wire(window: ShownWindow): WorkspaceWindow {
  return {
    arrangement: window.arrangement,
    sidebar: window.sidebar,
    sessionList: window.sessionList,
    showing: window.showing.kind,
    ...(window.showing.kind === "widget"
      ? { widget: { plugin: window.showing.widget.plugin, id: window.showing.widget.id } }
      : {}),
    panel: wirePanel(window.panel),
    columns: window.columns.map((column) => ({
      widthPercent: column.widthPercent,
      panes: column.panes.map((pane) => ({
        heightPercent: pane.heightPercent,
        focused: pane.focused,
        item: wireItem(pane.item),
      })),
    })),
  }
}

function wirePanel(panel: ShownPanel): WorkspaceWindow["panel"] {
  return {
    open: panel.open,
    tabs: panel.tabs.map(wireWidget),
    ...(panel.front ? { front: wireWidget(panel.front) } : {}),
  }
}

function wireWidget(widget: ShownPanel["tabs"][number]): WorkspaceWidget {
  return { plugin: widget.plugin, id: widget.id }
}

function wireItem(item: ShownItem): WorkspacePaneItem {
  switch (item.kind) {
    case "conversation":
      return conversationId.test(item.sessionId)
        ? { kind: "session", sessionId: item.sessionId }
        : { kind: "draft" }
    case "draft":
      return { kind: "draft" }
    case "terminal":
      return { kind: "terminal" }
    case "app":
      return { kind: "plugin", plugin: { pluginId: item.app.appId, view: item.app.view } }
    case "widget":
      return {
        kind: "widget",
        widget: wireWidget(item.widget),
      }
  }
}
