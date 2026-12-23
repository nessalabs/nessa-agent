import {
  pageMessages,
  type PageCommand,
  type PageContext,
  type PageHostContext,
  type PageReference,
  type PageTheme,
} from "../protocol/page-messages.js"
import { refusalCode } from "../application/refusal-code.js"
import type { PageLink } from "../transport/page-link.js"
import type { NessaClient } from "./nessa-client.js"

/** Where a page asks for something to be opened: in its own place, or beside it. */
export interface PageOpenOptions {
  readonly opens?: "here" | "beside"
}

/**
 * What Nessa gives a plugin's page as `window.nessa`, before any of the page's
 * own scripts run.
 *
 * @example
 * ```ts
 * import type { NessaPage } from "@nessa/client"
 * declare const nessa: NessaPage
 *
 * nessa.onContext(({ projectId }) => {
 *   if (projectId) void nessa.client.conversation.create({ channelId: projectId })
 * })
 * ```
 */
export interface NessaPage {
  /**
   * The client Nessa's own apps use, as the plugin: each call goes to the
   * window, which sends it on the plugin's own session, and the gateway decides
   * whether it runs. Ready at once. Read why one was refused with {@link refusal}.
   */
  readonly client: NessaClient
  /** The code a call was refused with, such as `forbidden`, whichever error it rejected with; undefined when nothing refused it. */
  refusal(error: unknown): string | undefined
  /** The last context the window gave, or undefined when none was heard yet. Subscribe with {@link onContext} to be told it. */
  readonly context: PageContext | undefined
  /** Nessa's theme now. Its CSS tokens on `:root` follow it by themselves. */
  readonly theme: PageTheme
  /** Hear where the page is shown: at once when it is known, then on each change. Returns an unsubscribe function. */
  onContext(handler: (context: PageContext) => void): () => void
  /** Hear a command of the plugin's that the person picked. One picked before anyone listened goes to the first listener. Returns an unsubscribe function. */
  onCommand(handler: (command: PageCommand) => void): () => void
  /** Hear Nessa's theme change. Read {@link theme} for the current one. Returns an unsubscribe function. */
  onTheme(handler: (theme: PageTheme) => void): () => void
  /**
   * Open something in Nessa's window. Allowed while the page has the keyboard,
   * or once after a picked command.
   * @throws NessaRpcError with `not_focused`, `not_found`, `forbidden`,
   * `invalid_request` or `unavailable`; nothing opened.
   */
  open(reference: PageReference, options?: PageOpenOptions): Promise<void>
}

function audience<T>() {
  const handlers = new Set<{ readonly hear: (value: T) => void }>()
  return {
    any: () => handlers.size > 0,
    join: (hear: (value: T) => void) => {
      const seat = { hear }
      handlers.add(seat)
      return () => {
        handlers.delete(seat)
      }
    },
    tell: (value: T) => {
      for (const { hear } of [...handlers]) {
        try {
          hear(value)
        } catch (cause) {
          queueMicrotask(() => {
            throw cause
          })
        }
      }
    },
  }
}

export function createNessaPage(
  link: PageLink,
  client: NessaClient,
  first: PageTheme,
  wear: (context: PageHostContext) => void,
): NessaPage {
  const contexts = audience<PageContext>()
  const commands = audience<PageCommand>()
  const themes = audience<PageTheme>()
  let context: PageContext | undefined
  let picked: PageCommand | undefined
  let theme = first
  let listening = false

  const listen = () => {
    if (listening) return
    listening = true
    link.tell(pageMessages.ready)
  }

  link.hear(pageMessages.context, (params) => {
    context = params as PageContext
    contexts.tell(context)
  })
  link.hear(pageMessages.command, (params) => {
    if (commands.any()) commands.tell(params as PageCommand)
    else if (listening) picked = params as PageCommand
  })
  link.hear(pageMessages.hostContext, (params) => {
    const next = params as PageHostContext
    wear(next)
    if (next.theme === theme) return
    theme = next.theme
    themes.tell(theme)
  })

  return {
    client,
    refusal: refusalCode,
    get context() {
      return context
    },
    get theme() {
      return theme
    },
    onContext: (handler) => {
      const leave = contexts.join(handler)
      if (context) handler(context)
      listen()
      return leave
    },
    onCommand: (handler) => {
      const leave = commands.join(handler)
      const kept = picked
      picked = undefined
      if (kept) handler(kept)
      listen()
      return leave
    },
    onTheme: (handler) => themes.join(handler),
    open: async (reference, options = {}) => {
      await link.ask(pageMessages.open, { ...reference, ...options })
    },
  }
}
