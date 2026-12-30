import { useMemo } from "react"
import type { ElementTarget } from "../../../browser/element-target"
import {
  addComposerElement,
  editComposerQuote,
  removeComposerQuote,
  type ComposerElementAdded,
} from "../../adapters/store/commands"
import { useWorkspaceDispatch, useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectComposerQuotes } from "../../adapters/store/selectors"
import { QUOTED_SELECTION_LIMITS, quotedCommentFits } from "../../model/quoted-selections"

type Refusal = Extract<ComposerElementAdded, { added: false }>["refusal"]

export function elementRefusalCopy(refusal: Refusal): string {
  switch (refusal) {
    case "too-many":
      return `A message can carry ${QUOTED_SELECTION_LIMITS.quotes} elements and quotes at most.`
    case "too-long":
      return "This message has no room for another element."
    case "empty":
      return "That element can’t be read. Click another one."
    case "gone":
      return "That chat is no longer here."
  }
}

export function useElementTarget(sessionId: string): ElementTarget {
  const dispatch = useWorkspaceDispatch()
  const quotes = useWorkspaceSelector((state) => selectComposerQuotes(state, sessionId))
  const acts = useMemo(
    () => ({
      add: ((passage, picture) => {
        const added = dispatch(addComposerElement({ sessionId, passage, picture }))
        return added.added
          ? added
          : { added: false, message: elementRefusalCopy(added.refusal) }
      }) satisfies ElementTarget["add"],
      remove: (quoteId: string) =>
        void dispatch(removeComposerQuote({ sessionId, quoteId })),
    }),
    [dispatch, sessionId],
  )
  return useMemo(
    () => ({
      ...acts,
      elements: quotes.filter(({ kind }) => kind === "element"),
      edit: (quoteId, comment) => {
        const fits = quotedCommentFits(quotes, quoteId, comment)
        dispatch(editComposerQuote({ sessionId, quoteId, comment }))
        return fits
      },
    }),
    [acts, dispatch, quotes, sessionId],
  )
}
