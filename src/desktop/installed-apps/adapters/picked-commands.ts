import type { PickedCommand } from "../../workspace/model/chat-command"
import { paneItemKey, appItem, type AppViewRef } from "../../workspace/model/pane-item"

export interface PickedCommands {
  pick(page: AppViewRef, picked: PickedCommand): void
  take(page: AppViewRef): PickedCommand | undefined
  openPass(page: AppViewRef): PickedCommand | undefined
  settled(page: AppViewRef): void
  personActed(): void
  watch(page: AppViewRef, waiting: () => void): () => void
}

export function pickedCommands(): PickedCommands {
  const held = new Map<string, PickedCommand>()
  const watchers = new Map<string, Set<() => void>>()
  let invited: { readonly key: string; readonly picked: PickedCommand } | undefined
  const keyOf = (page: AppViewRef) => paneItemKey(appItem(page))
  return {
    pick: (page, picked) => {
      const key = keyOf(page)
      held.set(key, picked)
      invited = { key, picked }
      for (const waiting of watchers.get(key) ?? []) waiting()
    },
    take: (page) => {
      const key = keyOf(page)
      const picked = held.get(key)
      held.delete(key)
      return picked
    },
    openPass: (page) => {
      const key = keyOf(page)
      return invited?.key === key && !held.has(key) ? invited.picked : undefined
    },
    settled: (page) => {
      if (invited?.key === keyOf(page)) invited = undefined
    },
    personActed: () => {
      invited = undefined
    },
    watch: (page, waiting) => {
      const key = keyOf(page)
      const watching = watchers.get(key) ?? new Set()
      watchers.set(key, watching.add(waiting))
      return () => {
        watching.delete(waiting)
        queueMicrotask(() => {
          if (watching.size > 0 || watchers.get(key) !== watching) return
          watchers.delete(key)
          held.delete(key)
          if (invited?.key === key) invited = undefined
        })
      }
    },
  }
}
