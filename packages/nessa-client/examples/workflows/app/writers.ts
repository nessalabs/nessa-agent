import type { NessaPage } from "@nessa/client"

import type { Clock } from "./desk"
import { isWriting, seenIn, type Writing } from "./model/writing"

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

interface Chat {
  readonly sessionId: string
  readonly turnId: string
  readonly text: string
}

const LOOK_AFTER_MS = 1_000
const GONE = ["session_not_found", "session_deleted"]

const askedFor = (words: string, workflowId: string, name: string) =>
  `${words}\n\nThis is about my Nessa workflow ${JSON.stringify(name)} (workflowId ${workflowId}). Read it, change it and save it with the nessa-workflows tools.`

export function openWriters({ nessa, clock, newId, changed, looked }: WritersParts) {
  const { sessions } = nessa.client
  const writings = new Map<string, Writing>()
  const chats = new Map<string, Chat>()

  const put = (workflowId: string, writing: Writing) => {
    writings.set(workflowId, writing)
    changed()
  }

  const follow = async (workflowId: string, sessionId: string): Promise<void> => {
    const isAsked = () => writings.get(workflowId)?.sessionId === sessionId
    if (!isAsked()) return
    try {
      const now = seenIn(await sessions.get({ sessionId }))
      await looked()
      if (!isAsked()) return
      put(workflowId, { ...now, sessionId })
      if (!isWriting(now)) return
    } catch (cause) {
      if (!isAsked()) return
      if (GONE.includes(nessa.refusal(cause) ?? "")) {
        chats.delete(workflowId)
        put(workflowId, { standing: "stopped" })
        return
      }
    }
    clock.after(LOOK_AFTER_MS, () => void follow(workflowId, sessionId))
  }

  return {
    of: (workflowId: string) => writings.get(workflowId),
    forget(workflowId: string) {
      writings.delete(workflowId)
      chats.delete(workflowId)
    },
    async ask(workflowId: string, name: string, words: string): Promise<void> {
      const { projectId } = nessa.context ?? {}
      const text = askedFor(words, workflowId, name)
      const before = chats.get(workflowId)
      const sessionId = before?.sessionId ?? newId()
      const turnId = before?.text === text ? before.turnId : newId()
      chats.set(workflowId, { sessionId, turnId, text })
      put(workflowId, { standing: "asking" })
      try {
        await sessions.create({ sessionId, projectId })
        await sessions.send({ sessionId, turnId, text, attachments: [], files: [] })
      } catch (cause) {
        if (GONE.includes(nessa.refusal(cause) ?? "")) chats.delete(workflowId)
        writings.delete(workflowId)
        changed()
        throw cause
      }
      chats.set(workflowId, { sessionId, turnId: newId(), text: "" })
      if (!writings.has(workflowId)) return
      put(workflowId, { standing: "writing", sessionId })
      clock.after(LOOK_AFTER_MS, () => void follow(workflowId, sessionId))
    },
  }
}
