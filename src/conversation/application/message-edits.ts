import type { AgentView } from "../model/agent-view"
import {
  afterView,
  arrived,
  pressed,
  typed,
  type MessageEdit,
} from "../model/message-edit"

export type HeldEdits = readonly (readonly [viewId: string, edit: MessageEdit])[]

export type MessageEdits = {
  readonly subscribe: (listener: () => void) => () => void
  readonly of: (viewId: string) => MessageEdit | undefined
  readonly type: (view: AgentView, text: string) => void
  readonly putBack: (view: AgentView) => void
  readonly press: (view: AgentView) => string
  readonly arrived: (turnId: string) => void
  readonly see: (view: AgentView) => void
  readonly held: () => HeldEdits
  readonly restore: (held: HeldEdits) => void
}

export function createMessageEdits(
  newId: () => string = () => crypto.randomUUID(),
): MessageEdits {
  const edits = new Map<string, MessageEdit>()
  const touched = new Set<string>()
  const listeners = new Set<() => void>()
  const put = (viewId: string, edit: MessageEdit | undefined) => {
    if (edits.get(viewId) === edit) return
    if (edit) edits.set(viewId, edit)
    else edits.delete(viewId)
    listeners.forEach((listener) => listener())
  }
  return {
    subscribe: (listener) => {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    of: (viewId) => edits.get(viewId),
    type: (view, text) => {
      touched.add(view.viewId)
      put(view.viewId, typed(view, edits.get(view.viewId), text))
    },
    putBack: (view) => {
      touched.add(view.viewId)
      put(view.viewId, undefined)
    },
    press: (view) => {
      const turnId = newId()
      touched.add(view.viewId)
      const edit = edits.get(view.viewId)
      if (edit) put(view.viewId, pressed(view, edit, turnId))
      return turnId
    },
    arrived: (turnId) => {
      for (const [viewId, edit] of [...edits]) put(viewId, arrived(edit, turnId))
    },
    held: () => [...edits],
    restore: (held) =>
      held.forEach(([viewId, edit]) => {
        if (!touched.has(viewId)) put(viewId, edit)
      }),
    see: (view) => put(view.viewId, afterView(view, edits.get(view.viewId))),
  }
}
