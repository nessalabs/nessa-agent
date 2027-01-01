import { useCallback } from "react"
import { composerFieldSelector } from "../../../../model/composer-field"
import { setComposerText, setViewSideChat } from "../../../adapters/store/commands"
import { useWorkspaceStore } from "../../../adapters/store/hooks"
import { selectComposerDraft } from "../../../adapters/store/selectors"
import { withAsked } from "../../../model/investigation/wording"

export function useAskInChat(sessionId: string | undefined) {
  const store = useWorkspaceStore()
  return useCallback(
    (step: string) => {
      if (sessionId === undefined) return
      const written = selectComposerDraft(store.getState(), sessionId)?.text ?? ""
      store.dispatch(setComposerText({ sessionId, text: withAsked(written, step) }))
      store.dispatch(setViewSideChat({ shown: true }))
      requestAnimationFrame(() =>
        document
          .querySelector<HTMLElement>(`[data-chat-views-side] ${composerFieldSelector}`)
          ?.focus(),
      )
    },
    [sessionId, store],
  )
}
