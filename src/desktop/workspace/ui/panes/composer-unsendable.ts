import { useMemo } from "react"
import { messageTooLong } from "../../adapters/store/commands"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChatMoving } from "../../adapters/store/selectors"
import type { ComposerDraft } from "../../application/workspace-state"
import { quotedMessageText, type QuotedPassage } from "../../model/quoted-selections"
import type { ComposerNote } from "../../../ui/composer"
import { messageTooLongCopy } from "../failure-copy"

export const movingCopy = "This chat is moving. Send this once it has arrived."

const noQuotes: readonly QuotedPassage[] = []

export function useUnsendable(
  draft: ComposerDraft | undefined,
  quotes: readonly QuotedPassage[] = noQuotes,
  sessionId = "",
): ComposerNote | undefined {
  const text = draft?.text ?? ""
  const isMoving = useWorkspaceSelector((state) => selectChatMoving(state, sessionId))
  return useMemo(() => {
    if (isMoving) return { tone: "neutral", text: movingCopy }
    return messageTooLong(quotedMessageText(quotes, text))
      ? { tone: "warning", text: messageTooLongCopy }
      : undefined
  }, [isMoving, quotes, text])
}
