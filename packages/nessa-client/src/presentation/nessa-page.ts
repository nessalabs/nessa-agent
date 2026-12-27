import {
  pageMessages,
  type PageCommand,
  type PageContext,
  type PageHostContext,
  type PagePick,
  type PagePicked,
  type PageReference,
  type PageTheme,
} from "../protocol/page-messages.js"
import { refusalCode } from "../application/refusal-code.js"
import type { PageLink } from "../application/page-link.js"
import type { ChatFiles } from "../application/client-files.js"
import type { LiveFeeds } from "../ports/live-feeds.js"
import type { PluginFollows } from "./client-follows.js"
import type { PluginGroups } from "./client-groups.js"

export interface PageOpenOptions {
  readonly opens?: "here" | "beside"
}

export type PageClient = PluginGroups &
  PluginFollows & { readonly files: ChatFiles; readonly live: LiveFeeds }

export interface NessaPage {
  readonly client: PageClient
  refusal(error: unknown): string | undefined
  readonly context: PageContext | undefined
  readonly theme: PageTheme
  onContext(handler: (context: PageContext) => void): () => void
  onCommand(handler: (command: PageCommand) => void): () => void
  onTheme(handler: (theme: PageTheme) => void): () => void
  open(reference: PageReference, options?: PageOpenOptions): Promise<void>
  pick<Kind extends PagePick["kind"]>(
    ask: Extract<PagePick, { kind: Kind }>,
  ): Promise<PagePicked[Kind] | null>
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
  client: PageClient,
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
    pick: async <Kind extends PagePick["kind"]>(
      ask: Extract<PagePick, { kind: Kind }>,
    ) => {
      const { picked } = (await link.ask(pageMessages.pick, ask)) as {
        picked: PagePicked[Kind] | null
      }
      return picked
    },
  }
}
