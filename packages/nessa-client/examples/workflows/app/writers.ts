import type { NessaPage } from "@nessa/client"

import type { Clock } from "./desk"
import {
  chatOf,
  hasArrived,
  isWriting,
  messageOf,
  standingIn,
  type Writing,
} from "./model/writing"

export interface WritersParts {
  readonly nessa: {
    readonly client: Pick<NessaPage["client"], "sessions">
    readonly context: { readonly projectId?: string } | undefined
    readonly refusal: NessaPage["refusal"]
  }
  readonly clock: Clock
  readonly newId: () => string
  readonly changed: () => void
  readonly looked: () => Promise<unknown>
}

interface Unsure {
  readonly turnId: string
  readonly text: string
}

const LOOK_AFTER_MS = 1_000
const MOST_CHATS = 20

export function openWriters({ nessa, clock, newId, changed, looked }: WritersParts) {
  const { sessions } = nessa.client
  const writings = new Map<string, Writing>()
  const deleted = new Map<string, number>()
  const unsure = new Map<string, Unsure>()

  const put = (workflowId: string, writing: Writing) => {
    writings.set(workflowId, writing)
    changed()
  }
  const isGone = (cause: unknown) =>
    ["session_not_found", "session_deleted"].includes(nessa.refusal(cause) ?? "")

  const chatNow = async (projectId: string, workflowId: string) => {
    const lists = await Promise.all([
      sessions.list({}),
      sessions.list({ archived: true }),
    ])
    const items = lists.flatMap((list) => list.items)
    const kept = new Map(items.map((item) => [item.sessionId, item]))
    for (let times = deleted.get(workflowId) ?? 0; times < MOST_CHATS; times += 1) {
      const chat = kept.get(chatOf(projectId, workflowId, times))
      if (!chat) continue
      deleted.set(workflowId, times)
      return chat
    }
    return undefined
  }

  const follow = async (
    workflowId: string,
    sessionId: string,
    turnId?: string,
  ): Promise<void> => {
    const isAsked = () => writings.get(workflowId)?.sessionId === sessionId
    if (!isAsked()) return
    try {
      const standing = standingIn(await sessions.get({ sessionId }), turnId)
      await looked()
      const { projectId = "" } = nessa.context ?? {}
      const chat = standing === "done" ? await chatNow(projectId, workflowId) : undefined
      if (!isAsked()) return
      const now = { standing, sessionId, said: chat?.preview ?? undefined }
      put(workflowId, now)
      if (!isWriting(now)) return
    } catch (cause) {
      if (!isAsked()) return
      if (isGone(cause)) {
        put(workflowId, { standing: "stopped" })
        return
      }
    }
    clock.after(LOOK_AFTER_MS, () => void follow(workflowId, sessionId, turnId))
  }

  const find = async (workflowId: string): Promise<void> => {
    const { projectId } = nessa.context ?? {}
    if (projectId === undefined || isWriting(writings.get(workflowId))) return
    const chat = await chatNow(projectId, workflowId)
    if (!chat || isWriting(writings.get(workflowId))) return
    const { sessionId, running } = chat
    const known = writings.get(workflowId)
    if (!running && known?.sessionId === sessionId) return
    put(workflowId, { standing: running ? "writing" : "earlier", sessionId })
    if (running) void follow(workflowId, sessionId)
  }

  const begin = async (projectId: string, workflowId: string): Promise<string> => {
    const times = deleted.get(workflowId) ?? 0
    const sessionId = chatOf(projectId, workflowId, times)
    try {
      await sessions.create({ sessionId, projectId })
      return sessionId
    } catch (cause) {
      if (!isGone(cause) || times + 1 >= MOST_CHATS) throw cause
      deleted.set(workflowId, times + 1)
      return begin(projectId, workflowId)
    }
  }

  return {
    of: (workflowId: string) => writings.get(workflowId),
    find,
    forget(workflowId: string) {
      writings.delete(workflowId)
    },
    async ask(workflowId: string, name: string, words: string): Promise<boolean> {
      const { projectId } = nessa.context ?? {}
      if (projectId === undefined) return false
      await find(workflowId)
      const text = messageOf(words, workflowId, name)
      const before = unsure.get(workflowId)
      const now = writings.get(workflowId)
      if (isWriting(now)) {
        if (before?.text !== text || now?.sessionId === undefined) return false
        const chat = await sessions.get({ sessionId: now.sessionId })
        if (!hasArrived(chat, before.turnId)) return false
        unsure.delete(workflowId)
        return true
      }
      const turnId = before?.text === text ? before.turnId : newId()
      const asking: Writing = { standing: "asking" }
      put(workflowId, asking)
      try {
        const sessionId = await begin(projectId, workflowId)
        unsure.set(workflowId, { turnId, text })
        await sessions.send({ sessionId, turnId, text, attachments: [], files: [] })
        unsure.delete(workflowId)
        if (writings.get(workflowId) !== asking) return true
        put(workflowId, { standing: "writing", sessionId })
        clock.after(LOOK_AFTER_MS, () => void follow(workflowId, sessionId, turnId))
        return true
      } catch (cause) {
        if (writings.get(workflowId) === asking) writings.delete(workflowId)
        changed()
        throw cause
      }
    },
  }
}
