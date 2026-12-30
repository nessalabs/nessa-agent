import { waitsForKey, type AgentView, type KeyAsk } from "../../../conversation"
import type { SavedSecret, SavedSecrets } from "./named-secrets"

export type AskingView = AgentView & { readonly key: KeyAsk }

export interface KeysOfChat {
  readonly asked: readonly AskingView[]
  readonly has: readonly SavedSecret[]
  readonly others: readonly SavedSecret[]
}

export function keysOfChat(
  saved: SavedSecrets | undefined,
  views: readonly AgentView[],
): KeysOfChat {
  const items = saved?.items ?? []
  const has = items.filter(({ inSession }) => inSession)
  const here = new Set(has.map(({ name }) => name))
  const newest = new Map<string, AskingView>()
  for (const view of views)
    if (waitsForKey(view) && !here.has(view.key.name)) newest.set(view.key.name, view)
  return {
    asked: [...newest.values()],
    has,
    others: items.filter(({ inSession }) => !inSession),
  }
}

export function keysStatus({ asked }: KeysOfChat): string | undefined {
  return asked.length > 0 ? `${asked.length} asked for` : undefined
}
