import { parseQualifiedId, qualifyEntityId } from "../model/gateway-id"
import { keptDraftChanges, keptDraftUnder, type KeptDraft } from "../model/kept-draft"
import type { DraftGateways, DraftKeeper, DraftWindow, KeptDraftStore } from "./ports"

const firstRetryMs = 1_000
const longestRetryMs = 30_000

const gatewayOf = (id: string) => parseQualifiedId(id).gatewayId

const at = (gatewayId: string, id: string) =>
  qualifyEntityId(gatewayId, parseQualifiedId(id).rawId)

export function createDraftKeeper({
  store,
  gateways,
  after,
}: {
  store: KeptDraftStore
  gateways: DraftGateways
  after: (ms: number, run: () => void) => unknown
}): DraftKeeper {
  const written = new Map<string, KeptDraft>()
  const waiting = new Map<string, KeptDraft>()
  let window: DraftWindow | null = null
  let isRead = false
  let isBusy = false
  let retryMs = firstRetryMs

  const later = (run: () => void) => {
    after(retryMs, run)
    retryMs = Math.min(retryMs * 2, longestRetryMs)
  }
  const lastingId = (id: string) => at(gateways.lasting(gatewayOf(id)), id)
  const homeOf = (name: string) => gateways.current(gatewayOf(name))
  const isGone = (name: string) =>
    homeOf(name) === undefined && gateways.standing(gatewayOf(name)) === "gone"

  const giveBack = () => {
    const returned: KeptDraft[] = []
    for (const [name, draft] of waiting) {
      const home = homeOf(name)
      if (home !== undefined) returned.push(keptDraftUnder(draft, home))
      if (home !== undefined || isGone(name)) waiting.delete(name)
    }
    if (returned.length > 0) window?.returned(returned)
  }

  const rehome = () => {
    const moved: { id: string; gatewayId: string }[] = []
    const gone: string[] = []
    for (const id of Object.keys(window?.held() ?? {})) {
      const name = lastingId(id)
      const home = homeOf(name)
      if (home !== undefined && home !== gatewayOf(id))
        moved.push({ id, gatewayId: home })
      else if (isGone(name)) gone.push(id)
    }
    if (moved.length > 0 || gone.length > 0) window?.rehomed({ moved, gone })
  }

  const heldByName = () => {
    const held = new Map<string, KeptDraft>()
    for (const draft of Object.values(window?.held() ?? {})) {
      const name = lastingId(draft.sessionId)
      if (!held.has(name) || gatewayOf(draft.sessionId) === homeOf(name))
        held.set(name, draft)
    }
    return held
  }

  const write = () => {
    if (isBusy || !isRead || !window) return
    const changes = new Map(
      [...keptDraftChanges(written, heldByName())].filter(([name]) => !waiting.has(name)),
    )
    if (changes.size === 0) return
    isBusy = true
    store
      .write(
        new Map(
          [...changes].map(([name, draft]) => [
            name,
            draft && keptDraftUnder(draft, gatewayOf(name)),
          ]),
        ),
      )
      .then(
        () => {
          for (const [name, draft] of changes)
            if (draft) written.set(name, draft)
            else written.delete(name)
          isBusy = false
          retryMs = firstRetryMs
          write()
        },
        () =>
          later(() => {
            isBusy = false
            write()
          }),
      )
  }

  const keep = () => {
    if (!isRead) return
    giveBack()
    rehome()
    write()
  }

  const read = () => {
    store.read().then(
      (drafts) => {
        isRead = true
        retryMs = firstRetryMs
        for (const draft of drafts) {
          written.set(draft.sessionId, draft)
          waiting.set(draft.sessionId, draft)
        }
        keep()
      },
      () => later(read),
    )
  }

  return {
    open(opened) {
      window = opened
      gateways.onChange(keep)
      read()
    },
    keep,
  }
}
