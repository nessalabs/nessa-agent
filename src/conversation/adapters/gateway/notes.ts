import type { SessionView } from "@nessa/client/internal"
import type { Note } from "../../model"

export function shownNote(note: SessionView["notes"][number]): Note {
  return {
    id: note.messageId,
    text: note.text,
    author: {
      kind: note.author.kind,
      surface: note.author.surface,
      ...(note.author.person ? { person: note.author.person } : {}),
      ...(note.author.personName ? { personName: note.author.personName } : {}),
      ...(note.author.you ? { you: true } : {}),
      ...(note.author.agent ? { agent: note.author.agent } : {}),
    },
    deliveryState: note.deliveryState,
    ...(note.retiredReason === undefined ? {} : { retiredReason: note.retiredReason }),
    ...(note.afterTurnId === undefined ? {} : { afterTurnId: note.afterTurnId }),
  }
}
