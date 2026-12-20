import { useCallback, useMemo } from "react"
import { editComposerQuote, removeComposerQuote } from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { useRememberedValue } from "../../adapters/store/remembered-session"
import { selectComposerQuotes } from "../../adapters/store/selectors"
import type { ComposerQuotes } from "../../../ui/composer-quotes"

export function useComposerQuotes(sessionId: string): ComposerQuotes {
  const dispatch = useWorkspaceDispatch()
  const live = useWorkspaceSelector((state) => selectComposerQuotes(state, sessionId))
  const quotes = useRememberedValue(sessionId, live)
  const onEdit = useCallback(
    (quoteId: string, comment: string) =>
      dispatch(editComposerQuote({ sessionId, quoteId, comment })),
    [dispatch, sessionId],
  )
  const onRemove = useCallback(
    (quoteId: string) => dispatch(removeComposerQuote({ sessionId, quoteId })),
    [dispatch, sessionId],
  )
  return useMemo(() => ({ quotes, onEdit, onRemove }), [quotes, onEdit, onRemove])
}
