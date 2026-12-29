import { useMemo } from "react"
import { messageTooLong } from "../../adapters/store/commands"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChatMoving, selectHandover } from "../../adapters/store/selectors"
import type { ComposerDraft } from "../../application/workspace-state"
import type { DraftImage } from "../../model/draft-images"
import { standing, takesMessages } from "../../model/handover"
import { quotedMessageText, type QuotedPassage } from "../../model/quoted-selections"
import type { ComposerNote } from "../../../ui/composer"
import { messageTooLongCopy } from "../failure-copy"

export const movingCopy = "This chat is moving. Send this once it has arrived."

const noQuotes: readonly QuotedPassage[] = []
const noImages: readonly DraftImage[] = []

export const fileLostCopy = (name: string): string =>
  `${name} was not kept on this device. Remove it or attach it again.`

export function useUnsendable(
  draft: ComposerDraft | undefined,
  quotes: readonly QuotedPassage[] = noQuotes,
  sessionId = "",
  images: readonly DraftImage[] = noImages,
): ComposerNote | undefined {
  const text = draft?.text ?? ""
  const isMoving = useWorkspaceSelector((state) => selectChatMoving(state, sessionId))
  const handover = useWorkspaceSelector((state) => selectHandover(state, sessionId))
  return useMemo(() => {
    if (handover && !takesMessages(handover))
      return { tone: "neutral", text: standing(handover) }
    if (isMoving) return { tone: "neutral", text: movingCopy }
    const lost = images.find((image) => image.lost)
    if (lost) return { tone: "warning", text: fileLostCopy(lost.name) }
    return messageTooLong(quotedMessageText(quotes, text))
      ? { tone: "warning", text: messageTooLongCopy }
      : undefined
  }, [handover, images, isMoving, quotes, text])
}
