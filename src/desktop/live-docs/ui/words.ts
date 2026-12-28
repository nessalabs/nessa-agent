import type { Lost } from "../application/ports"
import type { DocEnded, NotSaved } from "../model/doc"

const overWords: Readonly<Record<DocEnded, string>> = {
  no_access: "You can’t open this document any more.",
  deleted: "This was deleted.",
  failed: "This document can’t be opened right now.",
}

const notSavedWords: Readonly<Record<NotSaved, string>> = {
  read_only: "You can only read this document now.",
  too_large: "The document would be too large.",
  rejected: "The document was put back to what is saved.",
  no_access: "You can’t open this document any more.",
  deleted: "It was deleted.",
  failed: "The document stopped.",
  unreachable: "The connection was lost before it was saved.",
}

export function overNote(reason: DocEnded): string {
  return overWords[reason]
}

export function notSavedNote(title: string, { id, reason, words }: Lost) {
  const typed = words.trim()
  return {
    key: `live-doc:${id}`,
    title: title
      ? `Your last typing in ${title} wasn’t saved`
      : "Your last typing in a document wasn’t saved",
    body: typed ? `${notSavedWords[reason]} You typed: ${typed}` : notSavedWords[reason],
    ...(typed ? { details: typed, copyLabel: "Copy what you typed" } : {}),
  }
}
