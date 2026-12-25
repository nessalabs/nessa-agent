import {
  CallFailed,
  Refusal,
  refusalCode,
  terminalInputLimit,
  toBase64,
  type ClientGroups,
  type TerminalOutput,
  type TerminalSummary,
  type TerminalListed,
} from "@nessa/client/internal"
import type {
  TerminalFit,
  TerminalProtocolMessage,
  TerminalSource,
  TerminalView,
} from "../../application/ports"
import {
  TerminalOpenError,
  type TerminalEntry,
  type TerminalOpenFailure,
} from "../../model/terminal"
import { channelIdFrom, gatewayChannelId } from "./gateway-views"

export type TerminalCalls = Pick<
  ClientGroups["window"],
  | "openTerminal"
  | "listTerminals"
  | "attachTerminal"
  | "focusTerminal"
  | "fitTerminal"
  | "detachTerminal"
  | "writeTerminal"
  | "getTerminalHistory"
  | "closeTerminal"
  | "renameTerminal"
>

export interface TerminalClient {
  readonly window: TerminalCalls
  on(
    event: "terminals.outputAdded",
    handler: (output: TerminalOutput) => void,
  ): () => void
  on(
    event: "terminals.listChanged",
    handler: (listed: TerminalListed) => void,
  ): () => void
  onConnectionStateChange(handler: (state: { status: string }) => void): () => void
}

const openFailures: Readonly<Record<string, TerminalOpenFailure>> = {
  unavailable: "unavailable",
  terminal_limit_reached: "limit",
  terminal_folder_missing: "folder-missing",
  terminal_start_failed: "start-failed",
  project_not_found: "not-found",
  session_not_found: "not-found",
}

function openFailure(error: unknown): TerminalOpenFailure {
  const maybeHappened =
    (error instanceof Refusal || error instanceof CallFailed) && error.applied !== "no"
  if (maybeHappened && error instanceof CallFailed) return "start-unsure"
  const code = refusalCode(error)
  if (code === undefined || !Object.hasOwn(openFailures, code)) return "unavailable"
  const failure = openFailures[code]
  return failure === "start-failed" && maybeHappened ? "start-unsure" : failure
}

export function terminalEntry(summary: TerminalSummary): TerminalEntry {
  return {
    id: summary.terminalId,
    title: summary.title,
    kind: summary.kind,
    channelId: channelIdFrom(summary.projectId),
    ...(summary.sessionId === undefined ? {} : { conversationId: summary.sessionId }),
    requestId: summary.ofRequestId,
    folder: summary.folder,
    shell: summary.shell,
    runsOn: summary.runsOn,
    startedAtMs: summary.startedAtMs,
    state: summary.state,
    ...(summary.exitStatus === undefined ? {} : { exitStatus: summary.exitStatus }),
    ...(summary.endedAtMs === undefined ? {} : { endedAtMs: summary.endedAtMs }),
    ...(summary.programStatus === undefined
      ? {}
      : { programStatus: summary.programStatus }),
  }
}

/** The gateway's words for a shell's channel: none for its default one. */
function shellChannel(channelId: string | undefined): { projectId?: string } {
  const id = channelId === undefined ? undefined : gatewayChannelId(channelId)
  return id === undefined ? {} : { projectId: id }
}

interface LiveView {
  readonly terminalId: string
  readonly viewId: string
  readonly listeners: Set<(message: TerminalProtocolMessage) => void>
  /** The last fit; none until the view is first measured, so it is not attached. */
  fit: TerminalFit | null
  /** A fit that failed to reach a client also needs restoring once one is adopted. */
  attachment: "waiting-for-client" | "requested" | null
}

export function terminalGateway(options: {
  readonly connected: () => Promise<TerminalClient>
  readonly followClient?: (listener: (client: TerminalClient) => void) => () => void
  readonly newId: () => string
}): TerminalSource {
  const views = new Map<string, LiveView>()
  const focusedViews = new Map<string, LiveView>()
  const followers = new Set<(terminals: readonly TerminalEntry[]) => void>()
  let bound: TerminalClient | null = null
  let unbind: (() => void) | null = null
  let binding: Promise<TerminalClient> | null = null
  let pendingRestore: TerminalClient | null = null
  let stopFollowingClient: (() => void) | undefined
  let connectionRevision = 0
  let listChanges = 0
  let connectionEnd = new AbortController()

  const route = (terminalId: string, viewId: string) => `${terminalId} ${viewId}`
  const tell = (terminals: readonly TerminalSummary[]) => {
    const entries = terminals.map(terminalEntry)
    for (const follower of followers) follower(entries)
  }
  const warn = (what: string) => (error: unknown) =>
    console.warn(`A terminal ${what} was not taken`, error)
  const list = (client: TerminalClient) => {
    const revision = connectionRevision
    const changes = listChanges
    const newest = () =>
      bound === client && revision === connectionRevision && changes === listChanges
    void client.window.listTerminals().then(
      ({ items: terminals }) => {
        if (newest()) tell(terminals)
      },
      (error: unknown) => {
        const code = refusalCode(error)
        if (code === "unavailable" || code === "method_not_found") {
          if (newest()) tell([])
          return
        }
        warn("list")(error)
      },
    )
  }

  // The gateway runs requests side by side. Serialize view restoration with the
  // writes that follow it, including keys and any fits measured during restoration.
  let said: Promise<void> = Promise.resolve()
  const queue = (what: string, act: () => Promise<void>) => {
    said = said.then(act).catch(warn(what))
  }

  const restore = async (client: TerminalClient) => {
    if (pendingRestore !== client) return
    pendingRestore = null
    const revision = connectionRevision
    await Promise.all(
      Array.from(views.values(), async (view) => {
        if (!view.attachment || !view.fit) return
        const id = { terminalId: view.terminalId, viewId: view.viewId }
        try {
          view.attachment = "requested"
          await client.window.attachTerminal({ ...id, ...view.fit })
          if (
            revision === connectionRevision &&
            focusedViews.get(view.terminalId) === view
          ) {
            await client.window.focusTerminal({ ...id, ...view.fit })
          }
        } catch (error) {
          warn("view")(error)
        }
      }),
    )
  }

  const scheduleRestore = (client: TerminalClient) => {
    connectionRevision++
    if (followers.size > 0) list(client)
    pendingRestore = client
    queue("restore", () => restore(client))
  }

  /** A client may arrive from a terminal operation or be adopted by the workspace first. */
  const bind = (next: TerminalClient): TerminalClient => {
    if (next === bound) return next
    unbind?.()
    bound = next
    let lastStatus = "connected"
    const stops = [
      next.on("terminals.outputAdded", (output) => {
        const view = views.get(route(output.terminalId, output.viewId))
        if (!view) return
        let message: TerminalProtocolMessage
        try {
          message = JSON.parse(output.message) as TerminalProtocolMessage
        } catch {
          return
        }
        for (const listener of view.listeners) listener(message)
      }),
      next.on("terminals.listChanged", (listed) => {
        listChanges++
        tell(listed.terminals)
      }),
      next.onConnectionStateChange((state) => {
        // The client recovered its socket: the gateway's side is new.
        if (state.status === "connected" && lastStatus !== "connected") {
          scheduleRestore(next)
        } else if (state.status !== "connected" && lastStatus === "connected") {
          connectionRevision++
          connectionEnd.abort()
          connectionEnd = new AbortController()
          pendingRestore = null
        }
        lastStatus = state.status
      }),
    ]
    unbind = () => stops.forEach((stop) => stop())
    scheduleRestore(next)
    return next
  }

  const followClient = () => {
    stopFollowingClient ??= options.followClient?.(bind)
  }

  const stopFollowingIdleClient = () => {
    if (views.size > 0 || followers.size > 0) return
    stopFollowingClient?.()
    stopFollowingClient = undefined
  }

  const client = (): Promise<TerminalClient> => {
    binding ??= options
      .connected()
      .then(bind)
      .finally(() => {
        binding = null
      })
    return binding
  }

  const ready = async (view?: LiveView): Promise<TerminalCalls> => {
    const current = await client().catch((error: unknown) => {
      if (view && !view.attachment) view.attachment = "waiting-for-client"
      throw error
    })
    await restore(current)
    return current.window
  }

  const send = (
    what: string,
    act: (api: TerminalCalls) => Promise<unknown>,
    view?: LiveView,
  ) => {
    queue(what, async () => {
      await act(await ready(view))
    })
  }

  // Keys typed while earlier ones are still on their way go together, as
  // one input, when their turn comes: the gateway answers each request on
  // its own, so only one input per terminal may be out at a time.
  const typed = new Map<string, Uint8Array[]>()
  const type = (terminalId: string, bytes: Uint8Array) => {
    const waiting = typed.get(terminalId)
    if (waiting) {
      waiting.push(bytes)
      return
    }
    typed.set(terminalId, [bytes])
    queue("input", async () => {
      let pieces: Uint8Array[] = []
      const api = await ready().finally(() => {
        pieces = typed.get(terminalId) ?? []
        typed.delete(terminalId)
      })
      await write(api, terminalId, joined(pieces))
    })
  }

  return {
    follow(onList) {
      followClient()
      followers.add(onList)
      // A new follower on a bound client lists now; binding lists for it.
      if (bound && !binding) list(bound)
      else void client().catch(warn("list"))
      return () => {
        followers.delete(onList)
        stopFollowingIdleClient()
      }
    },
    async open(request, requestId, fit) {
      let current: TerminalClient
      try {
        current = await client()
      } catch {
        throw new TerminalOpenError("unavailable")
      }
      try {
        const { terminal } = await current.window.openTerminal(
          {
            ...(request.kind === "shell"
              ? shellChannel(request.channelId)
              : { sessionId: request.conversationId, command: request.command }),
            cols: fit.cols,
            rows: fit.rows,
          },
          { requestId },
        )
        return terminalEntry(terminal)
      } catch (error) {
        throw new TerminalOpenError(openFailure(error))
      }
    },
    view(terminalId): TerminalView {
      followClient()
      const view: LiveView = {
        terminalId,
        viewId: options.newId(),
        listeners: new Set(),
        fit: null,
        attachment: null,
      }
      const key = route(terminalId, view.viewId)
      views.set(key, view)
      let released = false
      const params = () => ({
        terminalId,
        viewId: view.viewId,
        ...(view.fit as TerminalFit),
      })
      const attach = (api: TerminalCalls) => {
        view.attachment = "requested"
        return api.attachTerminal(params())
      }
      return {
        subscribe(listener) {
          view.listeners.add(listener)
          return () => view.listeners.delete(listener)
        },
        fit(fit) {
          if (released) return
          view.fit = fit
          send(
            "view",
            async (api) => {
              if (released) return
              if (view.attachment === "requested") await api.fitTerminal(params())
              else await attach(api)
            },
            view,
          )
        },
        focus(fit) {
          if (released) return
          view.fit = fit
          focusedViews.set(terminalId, view)
          // Focus names a view the gateway holds: a view not shown yet is attached first.
          send(
            "focus",
            async (api) => {
              if (released) return
              if (view.attachment !== "requested") await attach(api)
              if (!released) await api.focusTerminal(params())
            },
            view,
          )
        },
        input(bytes) {
          if (!released) type(terminalId, bytes)
        },
        history(start, count) {
          if (!released && view.fit)
            send("history", (api) =>
              api.getTerminalHistory(
                { terminalId, viewId: view.viewId, start, count },
                { signal: connectionEnd.signal },
              ),
            )
        },
        release() {
          if (released) return
          released = true
          views.delete(key)
          if (focusedViews.get(terminalId) === view) focusedViews.delete(terminalId)
          view.listeners.clear()
          if (view.attachment === "requested") {
            send("release", (api) =>
              api.detachTerminal({ terminalId, viewId: view.viewId }),
            )
          }
          stopFollowingIdleClient()
        },
      }
    },
    input(terminalId, bytes) {
      type(terminalId, bytes)
    },
    async close(terminalId) {
      const current = await client()
      await current.window.closeTerminal({ terminalId })
    },
    async rename(terminalId, title) {
      const current = await client()
      await current.window.renameTerminal({ terminalId, title })
    },
  }
}

async function write(
  api: TerminalCalls,
  terminalId: string,
  bytes: Uint8Array,
): Promise<void> {
  let at = 0
  do {
    const piece = bytes.subarray(at, at + terminalInputLimit)
    await api.writeTerminal({ terminalId, data: toBase64(piece) })
    at += terminalInputLimit
  } while (at < bytes.length)
}

function joined(pieces: readonly Uint8Array[]): Uint8Array {
  if (pieces.length === 1) return pieces[0] as Uint8Array
  const out = new Uint8Array(pieces.reduce((sum, piece) => sum + piece.length, 0))
  let at = 0
  for (const piece of pieces) {
    out.set(piece, at)
    at += piece.length
  }
  return out
}
