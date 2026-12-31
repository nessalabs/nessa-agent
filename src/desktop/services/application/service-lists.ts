import type { ServiceAct } from "../model/service"
import {
  looksAgain,
  newServiceList,
  serviceList,
  type ServiceList,
  type ServiceListEvent,
} from "../model/service-list"
import type { ServicesSource } from "./ports"

const LOOK_AGAIN_MS = 3_000

const unanswered = () => ({ ok: false, why: "unanswered" }) as const

export interface ServiceListOwner {
  readonly now: () => ServiceList
  readonly watch: (changed: () => void) => () => void
  readonly follow: (at: string | undefined) => void
  readonly read: () => Promise<void>
  readonly act: (serviceId: string, what: ServiceAct) => Promise<void>
}

function ownList(source: ServicesSource, sessionId: string): ServiceListOwner {
  let list = newServiceList
  let followed: { readonly at: string | undefined } | undefined
  let newest: Promise<void> | undefined
  let timer: ReturnType<typeof setTimeout> | undefined
  const watchers = new Set<() => void>()
  const become = (event: ServiceListEvent) => {
    list = serviceList(list, event)
    clearTimeout(timer)
    if (watchers.size > 0 && looksAgain(list))
      timer = setTimeout(() => void read(), LOOK_AGAIN_MS)
    for (const changed of [...watchers]) changed()
  }
  const readOnce = async () => {
    const ask = list.asked + 1
    become({ kind: "asked", ask })
    const answer = await source.list(sessionId).catch(unanswered)
    become(
      answer.ok
        ? { kind: "listed", ask, services: answer.value }
        : { kind: "unread", ask, why: answer.why },
    )
    if (list.asked !== ask) await newest
  }
  const read = async () => {
    if (watchers.size === 0) return
    newest = readOnce()
    await newest
  }
  return {
    now: () => list,
    watch: (changed) => {
      const watcher = () => changed()
      watchers.add(watcher)
      if (watchers.size > 1 && list.unread !== undefined && !list.isAsking) void read()
      return () => {
        watchers.delete(watcher)
        if (watchers.size > 0) return
        followed = undefined
        newest = undefined
        become({ kind: "left" })
      }
    },
    follow: (at) => {
      if (followed && followed.at === at) return
      followed = { at }
      void read()
    },
    read,
    act: async (serviceId, what) => {
      if (Object.hasOwn(list.acts, serviceId)) return
      become({ kind: "acted", serviceId, act: what })
      const answer = await source.act(sessionId, serviceId, what).catch(unanswered)
      await read()
      become({ kind: "answered", serviceId, ...(answer.ok ? {} : { why: answer.why }) })
    },
  }
}

const owners = new WeakMap<ServicesSource, Map<string, ServiceListOwner>>()

export function serviceListOf(
  source: ServicesSource,
  sessionId: string,
): ServiceListOwner {
  const known = owners.get(source) ?? new Map<string, ServiceListOwner>()
  owners.set(source, known)
  const owner = known.get(sessionId) ?? ownList(source, sessionId)
  known.set(sessionId, owner)
  return owner
}
