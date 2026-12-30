import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useSyncExternalStore,
} from "react"
import { viewBounds } from "@nessa/client/internal"
import { createMessageEdits, type MessageEdits } from "../application/message-edits"
import type { AgentView } from "../model/agent-view"
import { messageOn } from "../model/message-edit"

const MessageEditsContext = createContext<MessageEdits>(createMessageEdits())

export const MessageEditsProvider = MessageEditsContext.Provider

export function usePressedTurns(views: readonly AgentView[] = []) {
  const edits = useContext(MessageEditsContext)
  const waiting = useSyncExternalStore(edits.subscribe, () =>
    views
      .flatMap(({ viewId }) => edits.of(viewId)?.pressed ?? [])
      .map(({ turnId }) => turnId)
      .join(" "),
  )
  const turnIds = useMemo(() => (waiting === "" ? [] : waiting.split(" ")), [waiting])
  return { turnIds, arrived: edits.arrived }
}

export function useArrival(
  turnId: string | undefined,
  arrived: (turnId: string) => void,
) {
  useEffect(() => {
    if (turnId !== undefined) arrived(turnId)
  }, [turnId, arrived])
}

export function useMessageEdit(view: AgentView) {
  const edits = useContext(MessageEditsContext)
  const edit = useSyncExternalStore(edits.subscribe, () => edits.of(view.viewId))
  useEffect(() => edits.see(view), [edits, view])
  return {
    message: messageOn(view, edit, viewBounds.messageCharacters),
    type: (text: string) => edits.type(view, text),
    putBack: () => edits.putBack(view),
    press: () => edits.press(view),
  }
}
