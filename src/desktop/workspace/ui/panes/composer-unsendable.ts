import { useMemo } from "react"
import { messageTooLong } from "../../adapters/store/commands"
import type { ComposerDraft } from "../../application/workspace-state"
import { quotedMessageText, type QuotedPassage } from "../../model/quoted-selections"
import type { ComposerNote } from "../../../ui/composer"
import { messageTooLongCopy } from "../failure-copy"

const noQuotes: readonly QuotedPassage[] = []

export function useUnsendable(
  draft: ComposerDraft | undefined,
  quotes: readonly QuotedPassage[] = noQuotes,
): ComposerNote | undefined {
  const text = draft?.text ?? ""
  return useMemo(
    () =>
      messageTooLong(quotedMessageText(quotes, text))
        ? { tone: "warning", text: messageTooLongCopy }
        : undefined,
    [quotes, text],
  )
}
