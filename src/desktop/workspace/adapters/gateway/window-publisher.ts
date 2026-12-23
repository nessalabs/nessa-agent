/**
 * The `WindowPublisher` over the window's gateway client: what the window
 * shows, told with `client.workspace.publish`, for the person's agents to
 * read (`read_window`). The gateway keeps it only while this connection is
 * open, so it is said again each time the connection comes back.
 *
 * ```text
 * publish(window) ─▶ latest ─▶ flush: one publication at a time, the newest last
 *   connected client ─▶ workspace.publish(windowId, revision + 1, wire(latest))
 *   the connection back (`connected`) ─▶ flush again
 *   closed, no client, or refused for now (`temporarily_unavailable`…) ─▶ again after retryMs
 *   refused for good (`invalid_request`…) ─▶ logged; a withdrawal is owed in
 *     its place, sent like any window, until the window changes
 * ```
 *
 * settled() ─▶ the revision the gateway holds for what the window shows now,
 *   once nothing is left to send: what a change an agent asked for
 *   (`window-commands.ts`) answers with
 *
 * `windowId` is this window's for its whole life, and its revisions go on
 * rising across connections, so the gateway reads a connection it left
 * behind as the same window, older.
 *
 * A session's id is its conversation's (`gateway-source.ts`). An id that is
 * not a conversation's — a sample's — is said as a draft: nothing the
 * gateway could look up.
 */
import {
  refusalCode,
  type ClientGroups,
  type ConnectionState,
  type WorkspacePaneItem,
  type WorkspaceWidget,
  type WorkspaceWindow,
} from "@nessa/client/internal"
import type { WindowPublisher } from "../../application/ports"
import type { ShownItem, ShownPanel, ShownWindow } from "../../model/shown-window"

/** What publishing asks of the window's gateway client. */
export interface WindowPublishClient {
  readonly calls: { readonly window: Pick<ClientGroups["window"], "publish"> }
  onConnectionStateChange(handler: (state: ConnectionState) => void): () => void
}

/**
 * Refusals that say the window itself is wrong, or that this gateway takes
 * none: sending it again would be refused again. Any other refusal is
 * for now, and the window is sent again.
 */
const refusedForGood = new Set([
  "invalid_request",
  "forbidden",
  "unknown_method",
  "conversations_not_configured",
])

const conversationId = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

export function windowPublisher(options: {
  connected: () => Promise<WindowPublishClient>
  after: (ms: number, run: () => void) => () => void
  retryMs: number
  /** This window's own id; a new one by default. */
  windowId?: string
}): WindowPublisher {
  const windowId = options.windowId ?? crypto.randomUUID()
  // `undefined` until the window has said anything.
  let latest: ShownWindow | null | undefined
  let revision = 0
  let sending = false
  let owed = false
  let watched: WindowPublishClient | undefined
  let unwatch: (() => void) | undefined
  let cancelRetry: (() => void) | undefined
  // The revision the gateway took for `latest`, while nothing newer is owed.
  let held: number | undefined
  let waiting: Array<(revision: number) => void> = []
  const settle = () => {
    if (held === undefined || sending || owed) return
    const revision = held
    const settled = waiting
    waiting = []
    for (const resolve of settled) resolve(revision)
  }

  const retry = () => {
    if (cancelRetry) return
    cancelRetry = options.after(options.retryMs, () => {
      cancelRetry = undefined
      void flush()
    })
  }
  /** Says it again on this client's connection coming back, or on the next one. */
  const watch = (client: WindowPublishClient) => {
    if (watched === client) return
    unwatch?.()
    watched = client
    unwatch = client.onConnectionStateChange((state) => {
      if (state.status === "connected") void flush()
      else if (state.status === "closed") retry()
    })
  }
  const flush = async (): Promise<void> => {
    if (latest === undefined) return
    if (sending) {
      owed = true
      return
    }
    held = undefined
    sending = true
    try {
      do {
        owed = false
        const client = await options.connected()
        watch(client)
        const window: ShownWindow | null | undefined = latest
        revision += 1
        try {
          const published = await client.calls.window.publish({
            windowId,
            revision,
            ...(window ? { window: wire(window) } : {}),
          })
          held = latest === window ? published.revision : undefined
        } catch (error) {
          const code = refusalCode(error)
          if (code === undefined || !refusedForGood.has(code)) throw error
          console.warn("The gateway refused what the window shows", error)
          // What it held before is not what the window shows now: withdrawn,
          // sent and sent again like any window, unless the window changes.
          if (window && latest === window) {
            latest = null
            owed = true
          }
        }
      } while (owed)
    } catch {
      retry()
    } finally {
      sending = false
    }
    // A change that came while a refused or failed publication was out.
    if (owed) void flush()
    else settle()
  }
  return {
    windowId,
    publish(window) {
      if (latest !== window) held = undefined
      latest = window
      void flush()
    },
    settled() {
      return new Promise((resolve) => {
        waiting.push(resolve)
        settle()
      })
    },
  }
}

/** The window in the protocol's words. */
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
        ? { kind: "conversation", conversationId: item.sessionId }
        : { kind: "draft" }
    case "draft":
      return { kind: "draft" }
    case "terminal":
      return { kind: "terminal" }
    case "app":
      return { kind: "app", app: { appId: item.app.appId, view: item.app.view } }
    case "widget":
      return {
        kind: "widget",
        widget: wireWidget(item.widget),
      }
  }
}
