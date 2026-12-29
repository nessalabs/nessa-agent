import {
  createContext,
  useContext,
  useLayoutEffect,
  useState,
  type ReactNode,
} from "react"
import { createBrowserForwards, type BrowserForwards } from "../../host/browser-forward"
import type { PaneKey } from "../split-panes/model/pane-layout"
import { bookmarksInMemory } from "./adapters/window-bookmarks"
import type { BookmarksStore } from "./application/bookmarks"
import { createAgentTabs, type AgentTabs } from "./agent-activity"
import { createBrowserSession, type BrowserSession } from "./browser-session"
import { LeftPages } from "./left-pages"
import { createOverlayHold, type OverlayHold } from "./overlay-hold"
import { createPageKeyboard, type PageKeyboard } from "./page-keyboard"
import { createPageZoom, type PageZoomStore } from "./page-zoom"

export interface PageSlotAt {
  readonly element: HTMLElement
  readonly pane: PaneKey
  readonly multi: boolean
}

export interface PageSlots {
  set(pageId: string, at: PageSlotAt): void
  remove(pageId: string, at: PageSlotAt): void
  get(pageId: string): PageSlotAt | null
  subscribe(listener: () => void): () => void
}

function createPageSlots(): PageSlots {
  const slots = new Map<string, PageSlotAt>()
  const listeners = new Set<() => void>()

  function publish() {
    for (const listener of [...listeners]) listener()
  }

  return {
    set(pageId: string, at: PageSlotAt) {
      slots.set(pageId, at)
      publish()
    },
    remove(pageId: string, at: PageSlotAt) {
      if (slots.get(pageId) !== at) return
      slots.delete(pageId)
      publish()
    },
    get(pageId: string) {
      return slots.get(pageId) ?? null
    },
    subscribe(listener: () => void) {
      listeners.add(listener)
      return () => {
        listeners.delete(listener)
      }
    },
  }
}

export interface BrowserRuntime {
  readonly bookmarks: BookmarksStore
  readonly agentTabs: AgentTabs
  readonly overlays: OverlayHold
  readonly slots: PageSlots
  readonly zoom: PageZoomStore
  readonly session: BrowserSession
  readonly leftPages: LeftPages
  readonly keyboard: PageKeyboard
  readonly forwards: BrowserForwards
}

export function createBrowserRuntime({
  bookmarks = bookmarksInMemory(),
}: { readonly bookmarks?: BookmarksStore } = {}): BrowserRuntime {
  const leftPages = new LeftPages()
  return {
    bookmarks,
    agentTabs: createAgentTabs(),
    overlays: createOverlayHold(),
    slots: createPageSlots(),
    zoom: createPageZoom(),
    session: createBrowserSession(leftPages),
    leftPages,
    keyboard: createPageKeyboard(),
    forwards: createBrowserForwards(),
  }
}

const defaultBrowserRuntime = createBrowserRuntime()
const BrowserRuntimeContext = createContext<BrowserRuntime>(defaultBrowserRuntime)

export function BrowserRuntimeProvider({
  runtime,
  children,
}: {
  runtime?: BrowserRuntime
  children: ReactNode
}) {
  const [owned] = useState(() => runtime ?? createBrowserRuntime())
  const value = runtime ?? owned
  return (
    <BrowserRuntimeContext.Provider value={value}>
      {children}
    </BrowserRuntimeContext.Provider>
  )
}

export function useBrowserRuntime(): BrowserRuntime {
  return useContext(BrowserRuntimeContext)
}

export function useBrowserOverlay(open: boolean, placement = ""): void {
  const { overlays } = useBrowserRuntime()
  useLayoutEffect(() => {
    overlays.changed()
    return () => {
      if (open) queueMicrotask(overlays.changed)
    }
  }, [overlays, open, placement])
}
